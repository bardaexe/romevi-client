// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Builds the overlay as a release does and looks at what its first picture waits for: every file and
// every kilobyte there is time the player looks at the opening. Plain JavaScript, as it drives Vite.
import { join } from "node:path"
import { beforeAll, expect, it, vi } from "vitest"
import { createBuilder } from "vite"

const ROOT = join(import.meta.dirname, "../..")
/** The longest the build may take, in milliseconds. */
const BUILD_MS = 120_000
/** What the app's first files may come to, in bytes as they are read. Raise it only for what the first picture shows. */
const MOST_SCRIPT = 620_000
const MOST_STYLE = 110_000
const MOST_PAGE = 12_000
/** What is loaded when it is needed: never with the first picture. */
const LATER = [/\/motion(-dom)?\//, /ui\/dialog-box/, /social\/(game-tab|settings-tab|profile|questions)\.tsx/, /servers\/server-page/, /friends\/friends-panel/, /src\/dev\//, /src\/app\//]

let files = []
/** The page's script and all it imports before it runs. */
let first = []

beforeAll(async () => {
  // The tests run React's development code; a release does not.
  vi.stubEnv("NODE_ENV", "production")
  const builder = await createBuilder({ root: ROOT, configFile: join(ROOT, "vite.config.ts"), mode: "production", logLevel: "silent", build: { write: false } })
  files = (await builder.build(builder.environments.overlay)).output
  const chunk = (name) => files.find((file) => file.fileName === name)
  const walk = (name, seen = new Set()) => {
    if (!seen.has(name)) {
      seen.add(name)
      for (const next of chunk(name).imports) walk(next, seen)
    }
    return seen
  }
  first = [...walk(files.find((file) => file.isEntry).fileName)].map(chunk)
}, BUILD_MS)

/** In bytes, with the line ends of a release's checkout: a Windows one has another byte in each. */
const size = (content) => Buffer.byteLength(typeof content === "string" ? content.replaceAll("\r\n", "\n") : content)
const bytes = (list) => list.reduce((total, file) => total + size(file.code ?? file.source), 0)

it("keeps the first files small", () => {
  expect(bytes(first)).toBeLessThan(MOST_SCRIPT)
  expect(bytes(files.filter((file) => /^assets\/social-.*\.css$/.test(file.fileName)))).toBeLessThan(MOST_STYLE)
  expect(bytes(files.filter((file) => file.fileName === "social.html"))).toBeLessThan(MOST_PAGE)
})

it("leaves out of them what the first picture does not show", () => {
  const modules = first.flatMap((file) => file.moduleIds.map((id) => id.replaceAll("\\", "/")))
  expect(modules.some((id) => id.endsWith("servers/servers-view.tsx"))).toBe(true)
  expect(modules.filter((id) => LATER.some((later) => later.test(id)))).toEqual([])
})

it("draws its shape before it asks for the app, and loads two faces with it", () => {
  const page = String(files.find((file) => file.fileName === "social.html").source)
  const shape = page.indexOf('id="opening"')
  const sheet = page.indexOf('rel="stylesheet"')
  expect(shape).toBeGreaterThan(0)
  expect(sheet).toBeGreaterThan(shape)
  expect(page.indexOf('type="module"')).toBeGreaterThan(sheet)
  expect(page.match(/\.woff2/g)).toHaveLength(2)
  const style = String(files.find((file) => /^assets\/social-.*\.css$/.test(file.fileName)).source)
  expect(style).not.toContain("@font-face")
})
