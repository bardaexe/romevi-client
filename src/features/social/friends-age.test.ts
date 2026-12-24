// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Friend, Friends } from "@romevi/social"
import { createQueryClient, socialKeys } from "@romevi/social/queries"
import { expect, it } from "vitest"
import { forgetOldStates, friendsOf } from "./friends-age"

const MINUTE = 60_000
const ana: Friend = { id: "ana", username: "ana", nickname: "Ana", avatar_url: null, online: true, playing: true, server: { id: "1", name: "Vice", icon_url: null } }
const list: Friends = { friends: [ana], incoming: [], outgoing: [], blocked: [] }
const away = { online: false, playing: false, server: null, nickname: "Ana" }

it("does not say who is online from long ago", () => {
  const at = 1000
  expect(friendsOf({ at, value: list }, at + MINUTE)).toBe(list)
  expect(friendsOf({ at, value: list }, at + 11 * MINUTE).friends[0]).toMatchObject(away)
  // The clock was set back: nobody knows how old it is.
  expect(friendsOf({ at, value: list }, at - 1).friends[0]).toMatchObject(away)
})

it("a page that is offline for long forgets it too, and still knows how old its list is", () => {
  const queries = createQueryClient()
  queries.setQueryData(socialKeys.friends, list, { updatedAt: 5000 })
  forgetOldStates(queries, 5000 + MINUTE)
  expect(queries.getQueryData(socialKeys.friends)).toBe(list)
  forgetOldStates(queries, 5000 + 11 * MINUTE)
  expect(queries.getQueryData<Friends>(socialKeys.friends)?.friends[0]).toMatchObject(away)
  expect(queries.getQueryState(socialKeys.friends)?.dataUpdatedAt).toBe(5000)
})
