// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { formatBytes, setLocale, t } from "@/i18n"
import { loadPack } from "@/i18n/test-packs"
import type { AssetsPrompt } from "@/lib/types"
import { AssetsPromptDialog, CHOICES, choicesFor } from "./assets-prompt"

const state = vi.hoisted(() => ({ snap: { job: { assets_prompt: null as AssetsPrompt | null } } }))
const assetsAnswer = vi.hoisted(() => vi.fn())
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/api/play", () => ({ assetsAnswer }))
// Portals are not emitted by server rendering: keep the dialog's own parts.
vi.mock("@/components/ui/dialog", () => ({
  Dialog: ({ eyebrow, title, description, children, footer }: Record<string, ReactNode>) => (
    <div>
      <p>{eyebrow}</p>
      <h2>{title}</h2>
      <p>{description}</p>
      {children}
      <footer>{footer}</footer>
    </div>
  ),
}))
afterEach(() => {
  state.snap.job.assets_prompt = null
  setLocale("en")
})

loadPack("de")

/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("'", "&#x27;")

const PROMPT: AssetsPrompt = {
  id: "assets-1",
  server: "0193b7d2-aaaa-7000-8000-000000000001",
  name: "Vice Roleplay",
  download_bytes: 1_932_735_283,
  files: 412,
  total_bytes: 2_469_606_195,
  free_bytes: 103_079_215_104,
  in_game: false,
}

it("shows nothing while no join waits", () => {
  expect(renderToStaticMarkup(<AssetsPromptDialog />)).toBe("")
})

it("names the server and shows the sizes and the room on the drive", () => {
  state.snap.job.assets_prompt = PROMPT
  const markup = renderToStaticMarkup(<AssetsPromptDialog />)
  expect(markup).toContain(html(t("servers.assets.title")))
  expect(markup).toContain("<span class=\"font-semibold text-fg\">Vice Roleplay</span>")
  expect(markup).toContain(t("servers.assets.downloadValue", { size: formatBytes(PROMPT.download_bytes), files: "412" }))
  expect(markup).toContain(formatBytes(PROMPT.total_bytes))
  expect(markup).toContain(formatBytes(PROMPT.free_bytes!))
  expect(markup).not.toContain(html(t("servers.assets.noRoom")))
  for (const choice of CHOICES) expect(markup).toContain(html(t(`servers.assets.${choice.id}`)))
  // Rendering answers nothing.
  expect(assetsAnswer).not.toHaveBeenCalled()
})

it("warns when the drive has no room, and leaves out a free space it cannot read", () => {
  state.snap.job.assets_prompt = { ...PROMPT, free_bytes: 1024 }
  expect(renderToStaticMarkup(<AssetsPromptDialog />)).toContain(html(t("servers.assets.noRoom")))
  state.snap.job.assets_prompt = { ...PROMPT, free_bytes: null }
  const markup = renderToStaticMarkup(<AssetsPromptDialog />)
  expect(markup).not.toContain(html(t("servers.assets.free")))
  expect(markup).not.toContain(html(t("servers.assets.noRoom")))
})

it("allows once without keeping it, and keeps only Allow for this server", () => {
  const sent = Object.fromEntries(CHOICES.map((choice) => [choice.id, [choice.answer, choice.remember]]))
  expect(sent).toEqual({
    once: ["download", false],
    remember: ["download", true],
    without: ["without", false],
    cancel: ["cancel", false],
  })
  expect(CHOICES[0].variant).toBe("primary")
})

it("asks a game on the server without a Cancel, with Not now for joining without them", () => {
  state.snap.job.assets_prompt = { ...PROMPT, in_game: true }
  const markup = renderToStaticMarkup(<AssetsPromptDialog />)
  expect(markup).toContain(html(t("servers.assets.eyebrowGame")))
  expect(markup).toContain(html(t("servers.assets.notNow")))
  expect(markup).not.toContain(`>${html(t("servers.assets.cancel"))}<`)
  expect(choicesFor({ ...PROMPT, in_game: true }).map((choice) => [choice.id, choice.answer, choice.remember])).toEqual([
    ["once", "download", false],
    ["remember", "download", true],
    ["notNow", "without", false],
  ])
  expect(choicesFor(PROMPT)).toBe(CHOICES)
})

it("is translated", () => {
  setLocale("de")
  state.snap.job.assets_prompt = PROMPT
  const markup = renderToStaticMarkup(<AssetsPromptDialog />)
  expect(markup).toContain("Vice Roleplay")
})
