import { expect, it } from "vitest"
import type { Project, Snapshot } from "@/lib/types"
import { sidebarGroups } from "./sidebar-groups"

const project = (repo: string, extra: Partial<Project> = {}) =>
  ({ name: repo, repo, gpu: [], custom: false, installed: false, favorite: false, watched: false, listing: { nuked: null, tier: "tracked" }, ...extra }) as Project

const snap = (items: Project[], custom: Project[] = []) =>
  ({ list: { items }, custom, settings: { show_nuked: false, list_sort: 0, list_tier: 0 } }) as unknown as Pick<Snapshot, "list" | "custom" | "settings">

const ids = (groups: ReturnType<typeof sidebarGroups>) => groups.map((g) => [g.id, g.rows.map((p) => p.repo)])

it("puts favourites, then watched, at the top, each project in one group only", () => {
  const groups = sidebarGroups(
    snap(
      [
        project("a/plain"),
        project("a/installed", { installed: true }),
        project("a/fav", { favorite: true, installed: true }),
        project("a/watch", { watched: true }),
        project("a/both", { favorite: true, watched: true }),
      ],
      [project("me/mine", { custom: true }), project("me/watched", { custom: true, watched: true })],
    ),
    "",
    0,
  )
  expect(ids(groups)).toEqual([
    ["favorites", ["a/fav", "a/both"]],
    ["watched", ["me/watched", "a/watch"]],
    ["custom", ["me/mine"]],
    ["installed", ["a/installed"]],
    ["all", ["a/plain"]],
  ])
})

it("filters the marked groups like the rest, and leaves out empty groups", () => {
  const groups = sidebarGroups(snap([project("a/fav", { favorite: true }), project("b/watch", { watched: true })]), "fav", 0)
  expect(ids(groups)).toEqual([["favorites", ["a/fav"]]])
})
