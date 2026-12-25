// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import type { JoinPrompt, Wish } from "@/api/types/permissions"
import { setLocale, t } from "@/i18n"
import { answersFor, PermissionsPromptDialog, sharedChoice } from "./permissions-prompt"

const state = vi.hoisted(() => ({ snap: { job: { join_prompt: null as JoinPrompt | null } } }))
const joinAnswer = vi.hoisted(() => vi.fn())
vi.mock("@/state/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state) }))
vi.mock("@/api/play", () => ({ joinAnswer }))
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
  state.snap.job.join_prompt = null
  setLocale("en")
})

/** Text as React writes it into markup. */
const html = (text: string) => text.replaceAll("&", "&amp;").replaceAll("'", "&#x27;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
const wish = (kind: Wish["kind"], what?: string, reason = "because"): Wish => ({ kind, ...(what ? { what } : {}), reasons: [{ resource: "hud", reason }], more: 0 })
const FILES = { download_bytes: 1_932_735_283, files: 412, total_bytes: 2_469_606_195, free_bytes: 103_079_215_104 }
const ask = (change: Partial<JoinPrompt>): JoinPrompt => ({ id: "join-1", name: "Leaf City", files: null, wishes: [], email_verified: true, restart: false, late_files_limit: 536_870_912, ...change })
const shown = (prompt: JoinPrompt): string => {
  state.snap.job.join_prompt = prompt
  return renderToStaticMarkup(<PermissionsPromptDialog />)
}
/** How often a choice is on. */
const chosen = (markup: string, label: string) => markup.split(/<button/).filter((button) => button.includes('data-state="on"') && button.includes(html(label))).length

it("shows nothing while no join waits", () => {
  expect(renderToStaticMarkup(<PermissionsPromptDialog />)).toBe("")
})

it("starts every wish on Don't allow and allows nothing by itself", () => {
  const markup = shown(ask({ wishes: [wish("microphone"), wish("screen"), wish("screenshots"), wish("profile", "email"), wish("profile", "about"), wish("late_files"), wish("site", "https://a.example.com")] }))
  expect(chosen(markup, t("servers.permissions.refuse"))).toBe(7)
  expect(chosen(markup, t("servers.permissions.allow"))).toBe(0)
  expect(chosen(markup, t("servers.permissions.visit"))).toBe(0)
  expect(markup).toContain(html(t("servers.permissions.title", { server: "Leaf City" })))
  for (const warning of ["recordWarns", "screenshotsWarns", "emailWarns"] as const) expect(markup).toContain(html(t(`servers.permissions.${warning}`)))
  expect(joinAnswer).not.toHaveBeenCalled()
})

it("chooses nothing about the files, and Join waits", () => {
  const markup = shown(ask({ files: FILES }))
  expect(markup).not.toContain('data-state="on"')
  expect(markup).toContain(html(t("servers.permissions.filesFirst")))
  const join = markup.split("<footer>")[1].split("</button>")[0]
  expect(join).toContain("disabled")
  expect(markup).not.toContain(html(t("servers.permissions.lead")))
})

it("warns when the drive has no room for the files", () => {
  expect(shown(ask({ files: { ...FILES, free_bytes: 1024 } }))).toContain(html(t("servers.permissions.filesNoRoom")))
  expect(shown(ask({ files: { ...FILES, free_bytes: null } }))).not.toContain(html(t("servers.permissions.filesFree")))
})

it("quotes the server's words as text, never as markup or a link", () => {
  const markup = shown(ask({ wishes: [{ ...wish("microphone", undefined, "<a href='https://evil.example'>win</a>"), more: 2 }] }))
  expect(markup).toContain("<blockquote")
  expect(markup).toContain(t("servers.permissions.serverSays"))
  expect(markup).not.toContain("<a ")
  expect(markup).toContain(t("servers.permissions.more", { count: 2 }))
  // Without a reason there is nothing to quote.
  expect(shown(ask({ wishes: [wish("screen", undefined, "")] }))).not.toContain("<blockquote")
})

it("offers two choices for a profile field, and none for an email address that is not confirmed", () => {
  const markup = shown(ask({ wishes: [wish("profile", "about")] }))
  expect(markup).not.toContain(html(t("servers.permissions.visit")))
  const unconfirmed = ask({ email_verified: false, wishes: [wish("profile", "email"), wish("microphone")] })
  expect(shown(unconfirmed)).toContain(html(t("servers.permissions.emailUnconfirmed")))
  expect(answersFor(unconfirmed, { email: "allow" })).toEqual([{ kind: "microphone", choice: "refuse" }])
})

it("sends an answer for every wish, a no where nothing was chosen", () => {
  const prompt = ask({ wishes: [wish("microphone"), wish("profile", "email"), wish("site", "https://a.example.com")] })
  expect(answersFor(prompt, { microphone: "visit", "https://a.example.com": "allow" })).toEqual([
    { kind: "microphone", choice: "visit" },
    { kind: "profile", what: "email", choice: "refuse" },
    { kind: "site", what: "https://a.example.com", choice: "allow" },
  ])
})

it("puts any number of sites in one row, whose choice is shown only when they share it", () => {
  const sites = Array.from({ length: 40 }, (_, n) => wish("site", `https://s${n}.example.com`))
  const markup = shown(ask({ wishes: sites }))
  expect(markup.match(/data-row/g)).toHaveLength(1)
  expect(markup).toContain(t("servers.permissions.sites", { count: 40 }))
  expect(sharedChoice(sites, {})).toBe("refuse")
  expect(sharedChoice(sites, { "https://s3.example.com": "allow" })).toBeNull()
})

it("says when the game restarts for the server, on the button too", () => {
  const markup = shown(ask({ restart: true }))
  expect(markup).toContain(html(t("servers.permissions.restart")))
  expect(markup).toContain(html(t("servers.permissions.restartJoin")))
  expect(shown(ask({ wishes: [wish("screen")] }))).not.toContain(html(t("servers.permissions.restartJoin")))
})
