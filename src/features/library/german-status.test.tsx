// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { setLocale } from "@/i18n"
import { loadPack } from "@/i18n/test-packs"

loadPack("de")
import type { Project, Snapshot, StageKind } from "@/lib/types"
import { JobCard } from "@/components/shell/job-card"
import { ActionNote, PrimaryAction } from "./primary-action"

const state = vi.hoisted(() => ({ snap: null as Snapshot | null, setTab: vi.fn(), setView: vi.fn() }))
vi.mock("@/state/store", () => ({
  useStore: (select: (s: typeof state) => unknown) => select(state),
  allProjects: (snap: Snapshot) => [...snap.custom, ...snap.list.items],
}))
vi.mock("@/state/snapshot", () => ({
  useJob: () => state.snap?.job,
  useAlias: () => (p: Project) => ({ name: p.name }),
}))
vi.mock("@/state/refresh", () => ({ run: vi.fn() }))
afterEach(() => { state.snap = null; setLocale("en") })

it.each([
  ["downloading", "Projekt wird heruntergeladen", "Download…"],
  ["building", "Wird kompiliert (beim ersten Mal dauert es mehrere Minuten)", "Kompilierung…"],
  ["warming", "Spiel-Shader werden für diesen Build vorbereitet (einmal pro Build)", "Vorbereitung…"],
  ["warming", "Pipelines früherer Spielstarts werden vorbereitet (nur neue)", "Vorbereitung…"],
] as const)("keeps %s compact in the button and job card but complete below the button", (kind, detail, compact) => {
  setLocale("de")
  const project = { repo: "example/project", name: "Example", previous_build: null } as Project
  state.snap = {
    custom: [], list: { items: [project] }, selected: project.repo,
    job: { running: true, repo: project.repo, stage: detail, stage_kind: kind as StageKind, failed: false, stoppable: false },
  } as unknown as Snapshot
  const button = renderToStaticMarkup(<PrimaryAction project={project} />)
  expect(button).toContain(compact)
  expect(button).not.toContain(detail)
  expect(renderToStaticMarkup(<ActionNote project={project} />)).toContain(detail)
  const card = renderToStaticMarkup(<JobCard />)
  expect(card).toContain(`>${compact}</p>`)
  expect(card).toContain(`title="${detail}"`)
  expect(card).not.toContain("line-clamp")
})

it.each(["update_failed", "failed"] as const)("keeps full %s details in the progress card even during finalization", (kind) => {
  setLocale("de")
  const detail = "Update fehlgeschlagen: Die alte Version ist weiterhin installiert (siehe Log)"
  const project = { repo: "example/project", name: "Example", previous_build: null } as Project
  state.snap = {
    custom: [], list: { items: [project] }, selected: project.repo,
    job: { running: true, repo: project.repo, stage: detail, stage_kind: kind, failed: true, stoppable: false },
  } as unknown as Snapshot
  const compact = kind === "update_failed" ? "Update fehlgeschlagen" : "Fehlgeschlagen"
  const button = renderToStaticMarkup(<PrimaryAction project={project} />)
  expect(button).toContain(compact)
  expect(button).not.toContain(detail)
  expect(renderToStaticMarkup(<ActionNote project={project} />)).toContain(detail)
  expect(renderToStaticMarkup(<JobCard />)).toContain(`>${detail}</p>`)
  state.snap.job.running = false
  expect(renderToStaticMarkup(<JobCard />)).toContain(`>${detail}</p>`)
})
