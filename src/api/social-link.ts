// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The overlay's way to the launcher (src-tauri/src/window/social/): its program answers calls at
// this page's own address, by the names and with the arguments of the window's commands. The
// arguments go in a header, because the engine shows its program no request's body.

import { inGame } from "@/lib/shell"

/** The header a call's arguments go in: JSON, URI-encoded. */
const ARGUMENTS = "x-social-arguments"
/** How long after a failed look for changes the next one waits, in milliseconds. */
const LOOK_AGAIN_MS = 1000

const send = (path: string, args: unknown) => fetch(path, { method: "POST", headers: { [ARGUMENTS]: encodeURIComponent(JSON.stringify(args ?? null)) } })

/** What the launcher answered, or what it refused with, thrown. */
async function read(response: Response): Promise<unknown> {
  const text = await response.text()
  if (response.ok) return text ? JSON.parse(text) : null
  let reason: unknown = text
  try {
    reason = JSON.parse(text)
  } catch {
    // Not the launcher's: the program's own words.
  }
  // What the window's command would have thrown: a sentence, or a refusal with its fields.
  throw reason
}

const post = async (path: string, args: unknown) => read(await send(path, args))

/** How long an answer asked for ahead is still the news, in milliseconds. */
const AHEAD_FOR_MS = 5000
/** What the overlay's first script asked before this file was there, by name and arguments (public/social-ahead.js). */
type Ahead = Map<string, { answer: Promise<Response>; at: number }>

/** The answer the first script asked for, for the first call of it. */
function askedAhead(name: string, args: unknown): Promise<Response> | null {
  const { romeviAhead } = globalThis as { romeviAhead?: Ahead }
  const key = `${name} ${JSON.stringify(args ?? null)}`
  const asked = romeviAhead?.get(key)
  romeviAhead?.delete(key)
  return asked && performance.now() - asked.at < AHEAD_FOR_MS ? asked.answer : null
}

/** Calls the launcher's command `name`, as Tauri's `invoke` does in the window. */
export async function invokeFromOverlay<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  return (await read(await (askedAhead(name, args) ?? send(`/api/${name}`, args)))) as T
}

/** Calls `listener` whenever the launcher's state changed; returns the way to stop. */
export function onOverlayChange(listener: () => void): () => void {
  let stopped = false
  void (async () => {
    let after = 0
    while (!stopped) {
      try {
        const { n } = (await (await fetch(`/events?after=${after}`)).json()) as { n: number }
        if (n !== after && !stopped) listener()
        after = n
      } catch {
        await new Promise((done) => setTimeout(done, LOOK_AGAIN_MS))
      }
    }
  })()
  return () => {
    stopped = true
  }
}

/** Whether the overlay is wanted open, as the program says it (`window.romeviSocial`). */
interface Shown {
  open: boolean
  /** It is the panel now; unset by a program from before there was one. */
  compact?: boolean
}
const SHOWN_EVENT = "romevi-social"
type OverlayWindow = Window & { romeviSocial?: Shown }

/** In a browser: open from the start, toggled as the game's key does. */
const preview: Shown = { open: true, compact: false }

/**
 * Whether the overlay is wanted open now. Before the program said it, the page draws the open one: it
 * is started because the player opens it, and one started ahead shows nothing until it is asked for.
 */
export function overlayShown(): boolean {
  return inGame ? ((window as OverlayWindow).romeviSocial?.open ?? true) : preview.open
}

/** Whether the page is drawn in the panel now, not over the whole screen. */
export function overlayCompact(): boolean {
  return !!(inGame ? (window as OverlayWindow).romeviSocial : preview)?.compact
}

/** Whether the program that draws the page knows the panel: one from before it is always the whole screen. */
export function overlayHasCompact(): boolean {
  return (inGame ? (window as OverlayWindow).romeviSocial : preview)?.compact !== undefined
}

/** Makes the picture the panel or the whole screen: the program says it back (`onOverlayShown`). */
export async function setOverlayCompact(compact: boolean) {
  if (inGame) await post("/host/compact", compact).catch(() => undefined)
  else {
    preview.compact = compact
    window.dispatchEvent(new Event(SHOWN_EVENT))
  }
}

/** Calls `listener` when the overlay is wanted open or closed, or changes its shape; returns the way to stop. */
export function onOverlayShown(listener: () => void): () => void {
  window.addEventListener(SHOWN_EVENT, listener)
  return () => window.removeEventListener(SHOWN_EVENT, listener)
}

/** Tells the program that the page draws the open overlay now, or the closed one's notices. */
export async function overlayDrawn(open: boolean) {
  if (inGame) await post("/host/shown", open).catch(() => undefined)
}

/** Closes the overlay: the game slides it up. */
export async function closeOverlay() {
  if (inGame) await post("/host/close", null).catch(() => undefined)
  else previewShown(false)
}

/** In a browser, the game's key. */
export function previewShown(open: boolean) {
  preview.open = open
  window.dispatchEvent(new Event(SHOWN_EVENT))
}
