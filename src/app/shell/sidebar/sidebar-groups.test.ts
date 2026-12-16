// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from "vitest"
import type { Project, Snapshot } from "@/lib/types"
import { sidebarGroups } from "./sidebar-groups"

const project = (repo: string) => ({ name: repo, repo }) as Project
const snap = (items: Project[]) => ({ list: { items } }) as unknown as Pick<Snapshot, "list">

it("lists the channels in the launcher's order, in one group", () => {
  const items = ["romevi://release", "romevi://beta", "romevi://alpha"].map(project)
  expect(sidebarGroups(snap(items))).toEqual([{ id: "builds", rows: items }])
})

it("has no group without channels", () => {
  expect(sidebarGroups(snap([]))).toEqual([])
})
