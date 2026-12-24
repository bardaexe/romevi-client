// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { overlayDrawn, overlayShown } from "@/api/social-link"

/** The longest the first picture waits for its two faces, in milliseconds: the system's draw it after that. */
const FACES_WAIT_MS = 250

/** The opening that social.html itself draws (the overlay's shape, before any script). */
const opening = () => document.getElementById("opening")

/** Takes the opening away: the overlay is drawn in its place, or the overlay is closed. */
export function clearOpening() {
  opening()?.remove()
}

/** The first picture's faces, or the longest wait for them: a name must not change its width in sight. */
const faces = Promise.race([document.fonts?.ready, new Promise((done) => setTimeout(done, FACES_WAIT_MS))])

/** Tells the program that the overlay (or, closed, its notices) is on the page: worth showing. */
export async function tellDrawn() {
  await faces
  await overlayDrawn(overlayShown())
}
