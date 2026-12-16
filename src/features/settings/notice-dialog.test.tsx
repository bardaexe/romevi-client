// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { setLocale, t } from "@/i18n"
import { loadPack } from "@/i18n/test-packs"
import { NoticeDialog } from "./notice-dialog"

const state = vi.hoisted(() => ({
  snap: { notice_accepted: false, settings: { language: "de" } },
  dialog: null as null | { kind: "notice" }, open: vi.fn(),
}))
const run = vi.hoisted(() => vi.fn())
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/state/refresh", () => ({ run }))
// Portals are not emitted by server rendering. Keep the notice's real content and footer.
vi.mock("@/components/ui/dialog", () => ({
  Dialog: ({ className, children, footer }: { className: string; children: ReactNode; footer: ReactNode }) =>
    <div className={className}>{children}<footer>{footer}</footer></div>,
}))
afterEach(() => { state.snap.notice_accepted = false; state.dialog = null; setLocale("en"); run.mockClear() })

for (const tag of ["de", "fa"]) loadPack(tag)

it.each(["en", "de", "fa"])("keeps the notice footer responsive in %s without accepting it on render", (locale) => {
  setLocale(locale)
  const html = renderToStaticMarkup(<NoticeDialog />)
  expect(html).toContain("[&amp;_footer]:flex-wrap")
  expect(html).toContain("max-w-full whitespace-normal")
  expect(html).toContain('aria-label="' + t("settings.language.label") + '"')
  expect(run).not.toHaveBeenCalled()
})

it("keeps explicit German consent and the full legal notice", () => {
  setLocale("de")
  const html = renderToStaticMarkup(<NoticeDialog />)
  expect(t("legal.notice.agree")).toBe("Verstanden und einverstanden")
  expect(html).toContain("Verstanden und einverstanden")
  expect(html).toContain(t("legal.notice.closing"))
  expect(html).toContain(t("legal.notice.translationNote"))
  expect(html).toContain("Du musst das Spiel selbst bereitstellen.")
  expect(html.match(/<li /g)).toHaveLength(8)
})
