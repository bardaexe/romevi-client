import { afterEach, beforeAll, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { setLocale, t } from "@/i18n"
import type { Project, UpdateNotes } from "@/lib/types"
import { ProjectUpdateNotes, UpdateNotesContent, visibleCommits } from "./update-notes"

const state = vi.hoisted(() => ({ screenshot: false }))
vi.mock("@/lib/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
beforeAll(() => setLocale("en"))
afterEach(() => { state.screenshot = false; setLocale("en") })
const project = { repo: "private/project", built: "a".repeat(40), update: "b".repeat(40), branch: "private-branch" } as Project
const commits: UpdateNotes["commits"] = [
  { sha: "1111111a", title: "Merge is just a title", parent_count: 1 },
  { sha: "2222222b", title: "Integrate changes", parent_count: 2 },
  { sha: "3333333c", title: "Root commit", parent_count: 0 },
  { sha: "4444444d", title: "Octopus integration", parent_count: 3 },
]
const notes: UpdateNotes = { base: project.built!, head: project.update!, url: "https://github.com/owner/repo/compare/base...head", total: 25, files: 12, partial: false, category: "maintenance", commits }
const render = (n = notes) => renderToStaticMarkup(<UpdateNotesContent notes={n} error={null} />)

it("keeps details collapsed and does not expose endpoints on first render", () => {
  const html = renderToStaticMarkup(<ProjectUpdateNotes project={project} />)
  expect(html).toContain("<summary")
  expect(html).not.toContain("open=")
  expect(html).not.toContain(project.repo)
  expect(html).not.toContain(project.built)
  expect(html).toContain("lucide-git-commit-horizontal")
  expect(html).toContain("lucide-chevron-down")
})

it("omits the entire comparison in screenshot mode", () => {
  state.screenshot = true
  expect(renderToStaticMarkup(<ProjectUpdateNotes project={project} />)).toBe("")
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
  expect(html).toContain("File paths cannot guarantee any performance or build effect.")
  expect(html).toContain("View exact comparison")
  expect(html).toContain("lucide-external-link")
  expect(html).toContain("max-h-60")
  expect(html).toContain("overflow-y-auto")
  expect(html).not.toContain('type="checkbox"')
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

it.each(["en", "es", "fr", "ru", "zh-CN", "zh-TW", "hu", "pt-BR", "pl"])("renders merge controls and warnings in %s", (locale) => {
  setLocale(locale)
  const html = render({ ...notes, commits: [commits[1]] })
  expect(html).toContain('type="checkbox"')
  expect(html).not.toContain("library.overview.changes.")
  expect(html).toContain("<button")
})


it.each([
  ["hu", 0, "Újdonságok (0 commit)"],
  ["hu", 1, "Újdonságok (1 commit)"],
  ["hu", 2, "Újdonságok (2 commit)"],
  ["pt-BR", 0, "O que há de novo? (0 commit)"],
  ["pt-BR", 1, "O que há de novo? (1 commit)"],
  ["pt-BR", 2, "O que há de novo? (2 commits)"],
  ["pl", 0, "Co nowego? (0 commitów)"],
  ["pl", 1, "Co nowego? (1 commit)"],
  ["pl", 3, "Co nowego? (3 commity)"],
  ["pl", 5, "Co nowego? (5 commitów)"],
  ["pl", 22, "Co nowego? (22 commity)"],
])("uses %s plural rules for %s commits", (locale, count, expected) => {
  setLocale(String(locale))
  expect(t("library.overview.changes.count", { count })).toBe(expected)
})
