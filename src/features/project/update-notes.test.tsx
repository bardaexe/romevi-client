// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, beforeAll, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { setLocale, t } from "@/i18n"
import { loadPack } from "@/i18n/test-packs"
import { TooltipProvider } from "@/components/ui/tooltip"
import type { Project, UpdateNotes } from "@/lib/types"
import { PREVIEW_COMMITS, ProjectUpdateCard, UpdateNotesContent, visibleCommits } from "./update-notes"

const state = vi.hoisted(() => ({ screenshot: false }))
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))
// The window speaks English; the others are the repo's language packs, installed as a player would.
beforeAll(() => {
  for (const tag of ["de", "es", "fr", "ru", "zh-CN", "zh-TW", "hu", "pt-BR", "pl", "tr"]) loadPack(tag)
  setLocale("en")
})
afterEach(() => { state.screenshot = false; setLocale("en") })
const project = { repo: "private/project", built: "a".repeat(40), update: "b".repeat(40), branch: "private-branch" } as Project
const commits: UpdateNotes["commits"] = [
  { sha: "1111111a", title: "Merge is just a title", parent_count: 1 },
  { sha: "2222222b", title: "Integrate changes", parent_count: 2 },
  { sha: "3333333c", title: "Root commit", parent_count: 0 },
  { sha: "4444444d", title: "Octopus integration", parent_count: 3 },
]
const notes: UpdateNotes = { base: project.built!, head: project.update!, url: "https://github.com/owner/repo/compare/base...head", total: 25, files: 12, partial: false, category: "maintenance", commits }
const render = (shownNotes = notes) => renderToStaticMarkup(<TooltipProvider><UpdateNotesContent notes={shownNotes} error={null} /></TooltipProvider>)

it("starts collapsed, says what is offered and does not expose endpoints on first render", () => {
  const html = renderToStaticMarkup(<ProjectUpdateCard project={project} />)
  expect(html).toContain('aria-expanded="false"')
  expect(html).toContain("What&#x27;s new")
  expect(html).toContain("bbbbbbb")
  expect(html).toContain("aaaaaaa")
  expect(html).toContain("Later")
  expect(html).not.toContain("Update now")
  expect(html).not.toContain(project.repo)
  expect(html).not.toContain(project.built)
  expect(html).not.toContain("<ul")
  expect(html).toContain("lucide-chevron-down")
})

it("hides versions and the comparison in screenshot mode", () => {
  state.screenshot = true
  const html = renderToStaticMarkup(<ProjectUpdateCard project={project} />)
  expect(html).toContain("Version hidden")
  expect(html).not.toContain("bbbbbbb")
  expect(html).not.toContain("aria-expanded")
})

it("shows nothing without an offered update", () => {
  expect(renderToStaticMarkup(<ProjectUpdateCard project={{ ...project, update: null }} />)).toBe("")
})

it("filters by actual parents, preserving order, root commits and merge-like titles", () => {
  expect(visibleCommits(commits, false)).toEqual([commits[0], commits[2]])
  expect(visibleCommits(commits, true)).toEqual(commits)
  expect(commits).toHaveLength(4)
  expect(notes.total).toBe(25)
})

it("renders readable entries, full titles, neutral category and the existing caution", () => {
  const long = "A complete title <script> & " + "unbroken".repeat(100)
  const html = render({ ...notes, commits: [{ ...commits[0], title: long }] })
  expect(html).toContain("A complete title &lt;script&gt; &amp;")
  expect(html).toContain("unbroken".repeat(100))
  expect(html.indexOf("unbroken")).toBeLessThan(html.indexOf("1111111"))
  expect(html).toContain("Repository maintenance")
  expect(html).toContain("Changed files: 12")
  expect(html).toContain("No runtime source changes detected")
  expect(html).toContain('aria-label="File paths cannot guarantee any performance or build effect."')
  expect(html).toContain("View exact comparison")
  expect(html).toContain("lucide-arrow-up-right")
  expect(html).not.toContain("overflow-y-auto")
  expect(html).not.toContain('type="checkbox"')
})

it("shows the first commits and offers the rest inline", () => {
  const many = Array.from({ length: PREVIEW_COMMITS + 3 }, (_, i) => ({ sha: `${i}`.padStart(8, "0"), title: `Change ${i}`, parent_count: 1 }))
  const html = render({ ...notes, commits: many })
  expect(html).toContain(`Change ${PREVIEW_COMMITS - 1}<`)
  expect(html).not.toContain(`Change ${PREVIEW_COMMITS}<`)
  expect(html).toContain(`Show all ${PREVIEW_COMMITS + 3}`)
  expect(html).toContain('aria-expanded="false"')
  expect(render({ ...notes, commits: many.slice(0, PREVIEW_COMMITS) })).not.toContain("Show all")
})

it("hides real merge titles and offers an unchecked merge control", () => {
  const html = render()
  expect(html).toContain("Merge is just a title")
  expect(html).not.toContain("Integrate changes")
  expect(html).not.toContain("Octopus integration")
  expect(html).toContain('type="checkbox"')
  expect(html).toContain("Show merge commits")
  expect(html).not.toContain("checked=")
})

it("explains merge-only results and keeps the checkbox available", () => {
  const html = render({ ...notes, commits: [commits[1], commits[3]] })
  expect(html).toContain("Only merge commits are present.")
  expect(html).toContain('type="checkbox"')
  expect(html).not.toContain("<ul")
  expect(visibleCommits([commits[1], commits[3]], true)).toHaveLength(2)
})

it("handles empty and partial results without hiding warnings", () => {
  const html = render({ ...notes, commits: [], partial: true, category: "other" })
  expect(html).toContain("No commits in these results.")
  expect(html).toContain("Partial results; classification unavailable.")
  expect(html).toContain("Other or mixed changes")
  expect(html).not.toContain("No runtime source changes detected")
  expect(html).not.toContain('type="checkbox"')
})

it("retains loading and all existing error states", () => {
  const loading = renderToStaticMarkup(<UpdateNotesContent notes={null} error={null} />)
  expect(loading).toContain('aria-busy="true"')
  expect(loading).toContain("Loading changes")
  for (const [error, message] of [["rateLimit", "GitHub request limit"], ["missingBase", "Installed commit missing"], ["diverged", "History diverged"], ["unavailable", "Update details unavailable"], ["unexpected", "Could not load changes"]]) {
    const html = renderToStaticMarkup(<UpdateNotesContent notes={null} error={error} />)
    expect(html).toContain(message)
    expect(html).not.toContain("<ul")
  }
})

it.each(["de", "en", "es", "fr", "ru", "zh-CN", "zh-TW", "hu", "pt-BR", "pl", "tr"])("renders merge controls and warnings in %s", (locale) => {
  setLocale(locale)
  const html = render({ ...notes, commits: [commits[1]] })
  expect(html).toContain('type="checkbox"')
  expect(html).not.toContain("library.overview.changes.")
  expect(html).toContain("<button")
})


it.each([
  ["en", 1, "1 commit"],
  ["en", 39, "39 commits"],
  ["hu", 0, "0 commit"],
  ["hu", 2, "2 commit"],
  ["pt-BR", 0, "0 commit"],
  ["pt-BR", 1, "1 commit"],
  ["pt-BR", 2, "2 commits"],
  ["tr", 0, "0 commit"],
  ["tr", 1, "1 commit"],
  ["tr", 2, "2 commit"],
  ["pl", 0, "0 commitów"],
  ["pl", 1, "1 commit"],
  ["pl", 3, "3 commity"],
  ["pl", 5, "5 commitów"],
  ["pl", 22, "22 commity"],
  ["ru", 21, "21 коммит"],
])("uses %s plural rules for %s commits", (locale, count, expected) => {
  setLocale(String(locale))
  expect(t("library.overview.changes.commits", { count })).toBe(expected)
})
