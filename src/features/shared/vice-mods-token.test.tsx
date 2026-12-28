// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, it, vi } from "vitest"
import { t } from "@/i18n"
import { ViceModsDialog } from "./vice-mods-token"

const shell = vi.hoisted(() => ({ isOverlay: false }))
vi.mock("@/lib/shell", () => ({ get isOverlay() { return shell.isOverlay } }))
vi.mock("@/api/links", () => ({ openLink: vi.fn() }))
vi.mock("@/api/settings", () => ({ saveViceModsToken: vi.fn() }))
// Portals are not emitted by server rendering: keep the dialog's own parts.
vi.mock("@/components/ui/dialog", () => ({
  Dialog: ({ title, description, children, footer }: Record<string, ReactNode>) => <div>{title}{description}{children}<footer>{footer}</footer></div>,
}))

const html = (text: string) => text.replaceAll("'", "&#x27;")
const shown = (ended: boolean) => renderToStaticMarkup(<ViceModsDialog title="Leaf City" ended={ended} onSaved={() => {}} onCancel={() => {}} />)

it("says how to make a token that only reads, and hides what is typed", () => {
  const markup = shown(false)
  expect(markup).toContain(html(t("servers.viceMods.how")))
  expect(markup).toContain("projects:read")
  expect(markup).toContain('type="password"')
  expect(markup).not.toContain(html(t("servers.viceMods.ended")))
  expect(shown(true)).toContain(html(t("servers.viceMods.ended")))
})

it("has no field over the game", () => {
  shell.isOverlay = true
  const markup = shown(false)
  shell.isOverlay = false
  expect(markup).not.toContain("<input")
  expect(markup).not.toContain(t("servers.viceMods.save"))
  expect(markup).toContain(html(t("servers.viceMods.inGame")))
})
