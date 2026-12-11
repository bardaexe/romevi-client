import { expect, it } from "vitest"
import type { Project, Snapshot } from "@/lib/types"
import { sidebarGroups } from "./sidebar-groups"

const project = (repo: string) => ({ name: repo, repo }) as Project
const snap = (items: Project[]) => ({ list: { items } }) as unknown as Pick<Snapshot, "list">

it("lists the channels in the launcher's order, in one group", () => {
  const items = ["leonida://release", "leonida://beta", "leonida://alpha"].map(project)
  expect(sidebarGroups(snap(items))).toEqual([{ id: "builds", rows: items }])
})

it("has no group without channels", () => {
  expect(sidebarGroups(snap([]))).toEqual([])
})
