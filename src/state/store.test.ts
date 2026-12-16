// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { beforeEach, describe, expect, it, vi } from "vitest"
import { keepUnchanged } from "./keep-unchanged"

// A refresh keeps the objects of the parts that did not change (so what shows them does not
// draw again), and drops a pick whose project left the list, keeping the others.

const fresh = vi.fn()
vi.mock("@/api/snapshot", () => ({ snapshot: () => fresh() }))
vi.mock("./language", () => ({ followLanguage: () => undefined }))

function project(repo: string) {
  return { repo, name: repo, build_job: null }
}

function snapshotWith(repos: string[], status = "ready") {
  return { job: { log_lines: 0, running: false }, custom: [], list: { status, items: repos.map(project) }, settings: { language: null } }
}

describe("keepUnchanged", () => {
  it("keeps the old objects of parts that are equal, and the whole when nothing changed", () => {
    const before = { list: { items: [{ repo: "a" }, { repo: "b" }] }, job: { stage: "idle" } }
    const after = { list: { items: [{ repo: "a" }, { repo: "b" }] }, job: { stage: "building" } }
    const kept = keepUnchanged(before, after)
    expect(kept).not.toBe(before)
    expect(kept.list).toBe(before.list)
    expect(kept.job).toEqual(after.job)
    expect(keepUnchanged(before, structuredClone(before))).toBe(before)
  })
})

describe("refresh", () => {
  beforeEach(() => {
    vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined })
  })

  it("drops only the picks whose project left the list", async () => {
    const { useStore } = await import("./store")
    fresh.mockResolvedValueOnce(snapshotWith(["a", "b", "c"]))
    await useStore.getState().refresh()
    useStore.getState().togglePick("a")
    useStore.getState().togglePick("c")
    fresh.mockResolvedValueOnce(snapshotWith(["a", "b"]))
    await useStore.getState().refresh()
    expect(useStore.getState().picked).toEqual(["a"])
  })

  it("keeps the same snapshot object when nothing changed", async () => {
    const { useStore } = await import("./store")
    fresh.mockResolvedValueOnce(snapshotWith(["a"]))
    await useStore.getState().refresh()
    const first = useStore.getState().snap
    fresh.mockResolvedValueOnce(snapshotWith(["a"]))
    await useStore.getState().refresh()
    expect(useStore.getState().snap).toBe(first)
  })
})
