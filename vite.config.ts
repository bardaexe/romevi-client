// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

/// <reference types="vitest/config" />
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import path from "node:path"
import { defineConfig } from "vite"

/** The style sheet of the overlay in the game, which its own engine draws. */
const OVERLAY_SHEET = /^assets\/social-.*\.css$/

/** What of the overlay's width is not its page's: the friends list and the page's two sides, in rem. */
const BESIDE_THE_PAGE = 26
/** A container query's width, as Tailwind writes them. */
const CONTAINER = /@container\s*\(([^)]*?)([\d.]+)rem\)/g

/**
 * The overlay's engine reads no container queries: in its style sheet each `@container` with a width
 * becomes a media query, of that width and what lies beside the page. The window's sheet keeps them.
 */
const overlayMediaQueries = {
  name: "overlay-media-queries",
  generateBundle(_options: unknown, bundle: Record<string, { type: string; fileName: string; source?: string | Uint8Array }>) {
    const sheets = Object.values(bundle).filter((file) => OVERLAY_SHEET.test(file.fileName))
    if (!sheets.length) throw new Error("the overlay's style sheet was not built")
    for (const sheet of sheets) sheet.source = String(sheet.source).replaceAll(CONTAINER, (_, before: string, width: string) => `@media (${before}${Number(width) + BESIDE_THE_PAGE}rem)`)
  },
}

// Tauri serves the dev build on a fixed port and expects it to fail if taken.
export default defineConfig({
  plugins: [react(), tailwindcss(), overlayMediaQueries],
  resolve: { alias: { "@": path.resolve(import.meta.dirname, "src") } },
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "chrome120", sourcemap: false,
    // The window's page, and the overlay's in the game (src/social/).
    rolldownOptions: { input: { index: "index.html", social: "social.html" } } },
  // The portal's shared UI comes as TypeScript source: the tests compile it like the window's own.
  test: { server: { deps: { inline: ["@romevi/social"] } } },
})
