import { expect, it, vi } from "vitest"
import type { Project } from "@/lib/types"
import { hasVersions, isInstalled, sameCommit } from "./versions-list"

vi.mock("@/lib/store", () => ({ useStore: () => null, run: vi.fn() }))

const sha = "a1b2c3d4e5f6" + "0".repeat(28)
const version = (over: object) => ({ id: "x", commit: null, tag: null, title: "", date: null, prerelease: false, ...over })
const built = { kind: "git", installed: true, repo: "o/r", built: sha, release: null, listing: { nuked: null } } as unknown as Project

it("matches a commit written in full or shortened, never a short guess", () => {
  expect(sameCommit(sha, "a1b2c3d")).toBe(true)
  expect(sameCommit("A1B2C3D4E5F6", sha)).toBe(true)
  expect(sameCommit(sha, "a1b2c3")).toBe(false)
  expect(sameCommit(sha, "b1b2c3d4")).toBe(false)
  expect(sameCommit(null, sha)).toBe(false)
})

it("marks the installed commit or release", () => {
  expect(isInstalled(built, "commits", version({ commit: sha }))).toBe(true)
  expect(isInstalled(built, "commits", version({ commit: "f".repeat(40) }))).toBe(false)
  const fromRelease = { ...built, built: "v1.0.14", release: { tag: "v1.0.14", asset: "a.exe", kind: "setup" } } as Project
  expect(isInstalled(fromRelease, "releases", version({ tag: "v1.0.14" }))).toBe(true)
  expect(isInstalled(fromRelease, "releases", version({ tag: "v1.0.13" }))).toBe(false)
})

it("lists versions only for installed projects the launcher downloads itself", () => {
  expect(hasVersions(built)).toBe(true)
  expect(hasVersions({ ...built, installed: false })).toBe(false)
  expect(hasVersions({ ...built, kind: "zip" })).toBe(false)
  expect(hasVersions({ ...built, repo: "archive://abc" })).toBe(false)
  expect(hasVersions({ ...built, listing: { ...built.listing, nuked: "Taken down" } })).toBe(false)
  expect(hasVersions({ ...built, release: { tag: "x", asset: "y", kind: "source" } })).toBe(false)
})
