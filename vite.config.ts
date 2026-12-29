// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

/// <reference types="vitest/config" />
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import path from "node:path"
import { defineConfig } from "vite"

/** The style sheet of the overlay in the game, which its own engine draws. */
const OVERLAY_SHEET = /^assets\/social-.*\.css$/

/** What of the overlay's width is not its page's: the friends list and the page's two sides, in rem; the least of both, so that the panel at 880 px still shows how many play. */
const BESIDE_THE_PAGE = 23
/** A container query's width, as Tailwind writes them. */
const CONTAINER = /@container\s*\(([^)]*?)([\d.]+)rem\)/g

/**
 * The overlay's engine reads no container queries: in its style sheet each `@container` with a width
 * becomes a media query, of that width and what lies beside the page. The window's sheet keeps them.
 */
const overlayMediaQueries = {
  name: "overlay-media-queries",
  applyToEnvironment: (environment: { name: string }) => environment.name === "overlay",
  generateBundle(_options: unknown, bundle: Record<string, { type: string; fileName: string; source?: string | Uint8Array }>) {
    const sheets = Object.values(bundle).filter((file) => OVERLAY_SHEET.test(file.fileName))
    if (!sheets.length) throw new Error("the overlay's style sheet was not built")
    for (const sheet of sheets) sheet.source = String(sheet.source).replaceAll(CONTAINER, (_, before: string, width: string) => `@media (${before}${Number(width) + BESIDE_THE_PAGE}rem)`)
  },
}

/** What Vite puts in a page's head: its style sheet, its script, and the files that one imports. */
const HEAD_FILES = /^ *<(?:link rel="(?:stylesheet|modulepreload)"|script type="module")[^\n]*\n/gm

/**
 * The overlay's page draws its shape by itself (social.html): the files of the app come after it, so
 * that the engine draws the shape without waiting for them.
 */
const overlayShapeFirst = {
  name: "overlay-shape-first",
  // Not in `pnpm dev`, where one page's plugins are every page's, and React's own script stands in the head.
  apply: "build" as const,
  applyToEnvironment: (environment: { name: string }) => environment.name === "overlay",
  transformIndexHtml: {
    order: "post" as const,
    handler(html: string) {
      // The style sheet first: a script waits for the sheets before it.
      const files = (html.match(HEAD_FILES) ?? []).sort((a, b) => Number(b.includes("stylesheet")) - Number(a.includes("stylesheet")))
      if (!files.length) throw new Error("the overlay's page names no files")
      return html.replaceAll(HEAD_FILES, "").replace("  </body>", `${files.join("")}  </body>`)
    },
  },
}

/** The package build (docs/ROMEVI-MOD.md) runs beside a game only: it has the overlay's page and not the window's. */
const packaged = process.env.ROMEVI_PACKAGED === "1"

// Tauri serves the dev build on a fixed port and expects it to fail if taken.
export default defineConfig(({ command }) => ({
  plugins: [react(), tailwindcss(), overlayMediaQueries, overlayShapeFirst],
  resolve: { alias: { "@": path.resolve(import.meta.dirname, "src") } },
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "chrome120", sourcemap: false },
  // The window's page, and the overlay's in the game (src/social/), each built by itself: built
  // together, what the window uses of a shared file would be in the overlay's first files too.
  ...(command === "build" && {
    environments: {
      client: { build: { rolldownOptions: { input: { index: "index.html" } } } },
      overlay: { consumer: "client" as const, build: { emptyOutDir: packaged, rolldownOptions: { input: { social: "social.html" } } } },
    },
    builder: {
      async buildApp(builder) {
        if (!packaged) await builder.build(builder.environments.client)
        await builder.build(builder.environments.overlay)
      },
    },
  }),
  // The portal's shared UI comes as TypeScript source: the tests compile it like the window's own.
  test: { server: { deps: { inline: ["@romevi/social"] } } },
}))
