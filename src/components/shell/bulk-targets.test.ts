// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from "vitest"
import type { BulkKind, Project } from "@/lib/types"
import { bulkTargets, pickable } from "./bulk-targets"

const project = (repo: string, extra: Partial<Project> = {}) =>
  ({ repo, kind: "git", installed: false, update: null, standalone: false, listing: { nuked: null }, ...extra }) as Project

const projects = [
  project("a/new"),
  project("a/current", { installed: true }),
  project("a/behind", { installed: true, update: "b".repeat(40) }),
  project("a/standalone", { installed: true, standalone: true }),
  project("a/zip", { kind: "zip", installed: true }),
  project("a/local", { kind: "local", installed: true }),
  project("a/gone", { listing: { nuked: "taken down" } as Project["listing"] }),
  project("a/kept", { installed: true, update: "c".repeat(40), listing: { nuked: "taken down" } as Project["listing"] }),
]
const repos = (kind: BulkKind) => bulkTargets(kind, projects).map((p) => p.repo)

it("gives each bulk action only the projects it can do", () => {
  expect(repos("install")).toEqual(["a/new"])
  // A taken-down project is not updated again; its installed copy can still be uninstalled.
  expect(repos("update")).toEqual(["a/behind"])
  expect(repos("warm")).toEqual(["a/current", "a/behind", "a/zip", "a/kept"])
  expect(repos("uninstall")).toEqual(["a/current", "a/behind", "a/standalone", "a/zip", "a/kept"])
})

it("never picks a build already on the PC or a taken-down project that is not installed", () => {
  expect(projects.filter(pickable).map((p) => p.repo)).not.toContain("a/local")
  expect(projects.filter(pickable).map((p) => p.repo)).not.toContain("a/gone")
})
