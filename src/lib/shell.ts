// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Which of the launcher's two shells this page is: its window, or the overlay in the game.

/** The overlay's address in its own program (romevi-server crates/romevi-nui/src/social/web.rs). */
const OVERLAY_HOST = "social.romevi"

const here = typeof location === "undefined" ? { hostname: "", pathname: "" } : location

/** The overlay in the game: its program answers this page's calls. */
export const inGame = here.hostname === OVERLAY_HOST

/** In a browser, the overlay itself within its preview (src/social/preview.tsx). */
export const framed = !inGame && typeof location !== "undefined" && new URLSearchParams(location.search).has("framed")

/** The overlay, in the game or previewed in a browser (/social.html): no builds, no folders, no browser. */
export const isOverlay = inGame || here.pathname === "/social.html"
