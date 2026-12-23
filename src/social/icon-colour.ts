// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/**
 * Servo draws an inline SVG as a picture of its own, which does not know the page: `currentColor`
 * comes out black, and a fill from a class does not reach it. The SVG's own attributes do, so each
 * icon is given the colour the page computed for it, again whenever something that may change it
 * happened.
 */
const WATCHED = ["class", "style", "data-state", "data-highlighted", "data-theme", "aria-current", "aria-selected", "aria-checked", "disabled"]
/** What may colour an icon without changing an attribute. */
const EVENTS = ["pointerover", "pointerout", "focusin", "focusout", "transitionend", "animationend"]
/** A colour's whole, as a canvas gives its parts. */
const CHANNEL_MAX = 255

let asked = false
let icons = 0
/** A colour the SVG reader knows: Tailwind's `white/70` is computed as `oklab(...)`, which it draws black. */
const known = new Map<string, string>()
const pixel = document.createElement("canvas").getContext("2d", { willReadFrequently: true })

function plain(colour: string): string {
  if (colour.startsWith("rgb") || !pixel) return colour
  let rgba = known.get(colour)
  if (!rgba) {
    pixel.clearRect(0, 0, 1, 1)
    pixel.fillStyle = colour
    pixel.fillRect(0, 0, 1, 1)
    const [red, green, blue, alpha] = pixel.getImageData(0, 0, 1, 1).data
    rgba = `rgba(${red}, ${green}, ${blue}, ${(alpha / CHANNEL_MAX).toFixed(3)})`
    known.set(colour, rgba)
  }
  return rgba
}

function set(icon: SVGSVGElement, name: string, value: string) {
  if (icon.getAttribute(name) !== value) icon.setAttribute(name, value)
}

function paint() {
  asked = false
  // Every colour is read before anything is written, so the page is laid out once.
  const found = [...document.querySelectorAll<SVGSVGElement>("svg")].map((icon) => [icon, plain(getComputedStyle(icon).color)] as const)
  for (const [icon, colour] of found) {
    // Icons with the same source share one cached picture, and a change to one takes it from the others.
    if (!icon.dataset.icon) icon.dataset.icon = String(++icons)
    // React writes lucide's `xmlns` as a plain attribute; the engine's copy then has it twice and is not drawn.
    if (icon.hasAttribute("xmlns")) icon.removeAttribute("xmlns")
    if (icon.classList.contains("fill-current")) set(icon, "fill", "currentColor")
    set(icon, "color", colour)
  }
}

function ask() {
  if (asked) return
  asked = true
  requestAnimationFrame(paint)
}

/** Keeps every icon of the page in its colour. */
export function paintIcons() {
  new MutationObserver(ask).observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: WATCHED })
  for (const event of EVENTS) document.addEventListener(event, ask, true)
  ask()
}
