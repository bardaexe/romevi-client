// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import type { JoinPrompt, ServerMod, Wish } from "@/api/types/permissions"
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
const ask = (change: Partial<JoinPrompt>): JoinPrompt => ({ id: "join-1", name: "Leaf City", files: null, wishes: [], email_verified: true, restart: false, mods: null, try_again: null, vice_mods: null, late_files_limit: 536_870_912, ...change })
const shown = (prompt: JoinPrompt): string => {
  state.snap.job.join_prompt = prompt
  return renderToStaticMarkup(<PermissionsPromptDialog />)
}
/** How often a choice is on. */
const chosen = (markup: string, label: string) => markup.split(/<button/).filter((button) => button.includes('data-state="on"') && button.includes(html(label))).length

it("shows nothing while no join waits", () => {
  expect(renderToStaticMarkup(<PermissionsPromptDialog />)).toBe("")
})

it("starts every wish on Allow but the email address, and answers nothing by itself", () => {
  const markup = shown(ask({ wishes: [wish("microphone"), wish("screen"), wish("screenshots"), wish("profile", "email"), wish("profile", "about"), wish("late_files"), wish("site", "https://a.example.com")] }))
  expect(chosen(markup, t("servers.permissions.refuse"))).toBe(1)
  expect(chosen(markup, t("servers.permissions.allow"))).toBe(6)
  const email = markup.split("<section").find((row) => row.includes(html(t("servers.permissions.email"))))!
  expect(chosen(email, t("servers.permissions.refuse"))).toBe(1)
  // Every row can be set to no with one press.
  expect(markup.split(html(t("servers.permissions.refuse"))).length - 1).toBe(7)
  expect(chosen(markup, t("servers.permissions.visit"))).toBe(0)
  expect(markup).toContain(html(t("servers.permissions.title", { server: "Leaf City" })))
  for (const warning of ["recordWarns", "screenshotsWarns", "emailWarns"] as const) expect(markup).toContain(html(t(`servers.permissions.${warning}`)))
  expect(joinAnswer).not.toHaveBeenCalled()
})

it("starts the files on always; Join takes no press in the first moment", () => {
  const markup = shown(ask({ files: FILES }))
  expect(chosen(markup, t("servers.permissions.filesAlways"))).toBe(1)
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
  expect(answersFor(unconfirmed, { email: "allow" })).toEqual([{ kind: "microphone", choice: "allow" }])
})

it("says on the button that something is allowed, and only then", () => {
  const button = (prompt: JoinPrompt) => shown(prompt).split("<footer>")[1].split("</button>")[0]
  expect(button(ask({ wishes: [wish("microphone")] }))).toContain(t("servers.permissions.allowJoin"))
  expect(button(ask({ wishes: [wish("microphone")], restart: true }))).toContain(t("servers.permissions.allowRestartJoin"))
  expect(button(ask({ wishes: [wish("profile", "email")] }))).not.toContain(t("servers.permissions.allowJoin"))
})

it("sends an answer for every wish, what it started on where nothing was chosen", () => {
  const prompt = ask({ wishes: [wish("microphone"), wish("screenshots"), wish("profile", "email"), wish("site", "https://a.example.com")] })
  expect(answersFor(prompt, { microphone: "visit" })).toEqual([
    { kind: "microphone", choice: "visit" },
    { kind: "screenshots", choice: "allow" },
    { kind: "profile", what: "email", choice: "refuse" },
    { kind: "site", what: "https://a.example.com", choice: "allow" },
  ])
})

it("puts any number of sites in one row, whose choice is shown only when they share it", () => {
  const sites = Array.from({ length: 40 }, (_, n) => wish("site", `https://s${n}.example.com`))
  const markup = shown(ask({ wishes: sites }))
  expect(markup.match(/data-row/g)).toHaveLength(1)
  expect(markup).toContain(t("servers.permissions.sites", { count: 40 }))
  expect(sharedChoice(sites, {})).toBe("allow")
  expect(sharedChoice(sites, { "https://s3.example.com": "refuse" })).toBeNull()
})

it("says when the game restarts for the server, on the button too", () => {
  const markup = shown(ask({ restart: true }))
  expect(markup).toContain(html(t("servers.permissions.restart")))
  expect(markup).toContain(html(t("servers.permissions.restartJoin")))
  expect(shown(ask({ wishes: [wish("screen")] }))).not.toContain(html(t("servers.permissions.restartJoin")))
})

const mod = (name: string, change: Partial<ServerMod> = {}): ServerMod => ({ id: name, name, version: "1.2", creator: "maker", license: "MIT", source: "github", page: "", program: false, size: 1_048_576, news: "new", report: "https://portal.example/report-mod", ...change })
const mods = (...list: ServerMod[]) => ask({ mods: { list, download_bytes: 2_097_152, free_bytes: null } })

it("allows a server's mods all together or not at all, and says so on the button", () => {
  const markup = shown(mods(mod("Benches"), mod("Lamps", { news: null })))
  const footer = markup.split("<footer>")[1]
  expect(footer).toContain(`${t("servers.mods.join")}</button>`)
  expect(footer).not.toContain(t("servers.mods.joinRisky"))
  // Nothing to choose for one of them.
  expect(markup.split("<footer>")[0]).not.toContain("data-state")
  expect(markup).not.toContain(html(t("servers.mods.programsWarn")))
  expect(markup).toContain("maker · GitHub · 1.2 · 1.0 MB · MIT")
})

it("names every program with a warning, and calls joining risky", () => {
  const markup = shown(mods(mod("Benches"), mod("Menu", { program: true, news: "changed" })))
  expect(markup).toContain(html(t("servers.mods.programsWarn")))
  expect(markup.indexOf(">Menu<")).toBeLessThan(markup.indexOf(">Benches<"))
  expect(markup).toContain(t("servers.mods.changed"))
  expect(markup.split("<footer>")[1]).toContain(t("servers.mods.joinRisky"))
})

it("shows a mod's texts as text", () => {
  expect(shown(mods(mod("<img src=x>")))).not.toContain("<img")
})

it("asks whether what ended the game is tried again", () => {
  const markup = shown(ask({ try_again: "Menu" }))
  expect(markup).toContain(t("servers.mods.crashed", { name: "Menu" }))
  expect(markup.split("<footer>")[1]).toContain(t("servers.mods.again"))
})
