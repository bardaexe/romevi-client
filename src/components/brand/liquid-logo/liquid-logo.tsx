// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useRef, useState, type CSSProperties } from "react"
import { cn } from "@/lib/utils"
import { type Finish, LOGO_PATH } from "./logo-path"
import { createRenderer } from "./renderer"
import { StaticGloss, StaticLogo } from "./static-logo"

/**
 * The VIL mark as a liquid-filled vinyl: navy and translucent pink pigment held
 * between two clear acrylic faces. The logo's outline never moves; it is the
 * mask (CSS `mask-image`, so the wave cutouts stay vector-crisp at any size).
 * A WebGL fragment shader paints the liquid inside it.
 *
 * - Motion loops seamlessly every LOOP_SECONDS (every term is a whole-number
 *   harmonic of one phase angle), and never rotates.
 * - prefers-reduced-motion: one still frame.
 * - No WebGL (or a lost context): a static SVG with a quiet gradient.
 * - Pauses offscreen, in hidden tabs and while `paused`; frees its GL context on unmount.
 * - `speed` scales the flow (small marks need more of it to read as moving at all);
 *   `stirred` sloshes it: a quick surge when it turns on, then a slightly faster flow.
 */

const LOOP_SECONDS = 20

const MASK_URL = `url("data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="${LOGO_PATH}"/></svg>`,
)}")`

const maskStyle: CSSProperties = {
  maskImage: MASK_URL,
  WebkitMaskImage: MASK_URL,
  maskSize: "100% 100%",
  WebkitMaskSize: "100% 100%",
  maskRepeat: "no-repeat",
  WebkitMaskRepeat: "no-repeat",
}

const REST_LIGHT: [number, number] = [0.3, 0.24]

/** How long the flow keeps going after `paused` turns on, so a fade-out still moves. */
const PAUSE_LINGER_MS = 800

/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** The longest step the flow takes in one frame, in seconds (after a stall it does not jump). */
const LONGEST_STEP_SECONDS = 0.1
/** How much faster the flow runs while stirred. */
const STIRRED_PACE = 1.25
/** How quickly the pace eases toward the wanted one: its time constant, in seconds. */
const PACE_EASE_SECONDS = 0.35
/** How quickly a stir's surge dies away: its time constant, in seconds. */
const SURGE_FADE_SECONDS = 0.3
/** How much a fresh stir speeds the flow, times its speed. */
const SURGE_STRENGTH = 5
/** The share of the way to the pointer the highlight moves each frame. */
const LIGHT_FOLLOW = 0.06
/** How far the highlight leans toward the pointer at the logo's edge. */
const LIGHT_LEAN = 0.18

type Flow = { speed: number; stirred: boolean; paused: boolean; pausedAt: number; kick: boolean }

export function LiquidLogo({
  size = 128,
  className,
  speed = 1,
  stirred = false,
  paused = false,
  finish = "matte",
}: {
  size?: number
  className?: string
  speed?: number
  stirred?: boolean
  paused?: boolean
  finish?: Finish
}) {
  const hostRef = useRef<HTMLSpanElement>(null)
  const [fallback, setFallback] = useState(false)
  // Read by the frame loop, so changing them never rebuilds the GL context.
  const flow = useRef<Flow>({ speed, stirred, paused, pausedAt: 0, kick: false })
  const wake = useRef<(() => void) | null>(null)
  useEffect(() => {
    const current = flow.current
    if (stirred && !current.stirred) current.kick = true
    if (paused && !current.paused) current.pausedAt = performance.now()
    current.speed = speed
    current.stirred = stirred
    current.paused = paused
    wake.current?.()
  }, [speed, stirred, paused])

  useEffect(() => {
    const host = hostRef.current
    if (!host || fallback) return
    // A fresh canvas per run: dispose() loses the old one's context for good, and getContext on
    // that canvas would hand the lost context back (StrictMode runs this effect twice in dev,
    // which is how the mark used to drop to its static fallback).
    const canvas = document.createElement("canvas")
    canvas.className = "absolute inset-0 block size-full"
    host.appendChild(canvas)
    const renderer = createRenderer(canvas, finish)
    if (!renderer) {
      canvas.remove()
      setFallback(true)
      return
    }

    const motion = window.matchMedia("(prefers-reduced-motion: reduce)")
    // ?liquid-t=<seconds> freezes the loop at a time (for previews and screenshots).
    const frozenAt = new URLSearchParams(window.location.search).get("liquid-t")
    const frozen = frozenAt !== null ? Number(frozenAt) : null
    const phaseOffset = 0.7 // start mid-flow rather than at a symmetric pose
    let elapsed = 0
    let last = 0
    let raf = 0
    let onScreen = true
    let rate = flow.current.speed
    let surge = 0
    const light: [number, number] = [...REST_LIGHT]
    const target: [number, number] = [...REST_LIGHT]

    const phaseAt = (seconds: number) => ((seconds % LOOP_SECONDS) / LOOP_SECONDS) * Math.PI * 2 + phaseOffset
    const still = () => motion.matches || frozen !== null
    const paint = () => renderer.draw(phaseAt(frozen ?? elapsed), light)

    const asleep = () => {
      const current = flow.current
      return current.paused && performance.now() - current.pausedAt > PAUSE_LINGER_MS
    }

    const frame = (now: number) => {
      raf = 0
      const current = flow.current
      if (current.kick) {
        current.kick = false
        surge = 1
      }
      const deltaSeconds = last ? Math.min(LONGEST_STEP_SECONDS, (now - last) / MS_PER_SECOND) : 0
      last = now
      // Ease toward the wanted pace; a stir adds a surge that dies away in about half a second.
      rate += (current.speed * (current.stirred ? STIRRED_PACE : 1) - rate) * (1 - Math.exp(-deltaSeconds / PACE_EASE_SECONDS))
      surge *= Math.exp(-deltaSeconds / SURGE_FADE_SECONDS)
      elapsed += deltaSeconds * (rate + SURGE_STRENGTH * surge * current.speed)
      light[0] += (target[0] - light[0]) * LIGHT_FOLLOW
      light[1] += (target[1] - light[1]) * LIGHT_FOLLOW
      paint()
      schedule()
    }
    const schedule = () => {
      if (raf || still() || !onScreen || document.hidden || asleep()) {
        last = 0
        return
      }
      raf = requestAnimationFrame(frame)
    }
    const stop = () => {
      if (raf) cancelAnimationFrame(raf)
      raf = 0
      last = 0
    }
    const refresh = () => {
      stop()
      paint()
      schedule()
    }

    const visibilityObserver = new IntersectionObserver(([entry]) => {
      onScreen = entry.isIntersecting
      refresh()
    })
    visibilityObserver.observe(canvas)
    const resizeObserver = new ResizeObserver(() => {
      renderer.resize()
      paint()
    })
    resizeObserver.observe(canvas)
    document.addEventListener("visibilitychange", refresh)
    motion.addEventListener("change", refresh)

    // The highlight leans a little toward the pointer, like light on a disc
    // tilted in the hand. Only while animating.
    const onMove = (event: PointerEvent) => {
      const bounds = canvas.getBoundingClientRect()
      const x = (event.clientX - bounds.left) / bounds.width - 0.5
      const y = (event.clientY - bounds.top) / bounds.height - 0.5
      target[0] = REST_LIGHT[0] + Math.max(-0.5, Math.min(0.5, x)) * LIGHT_LEAN
      target[1] = REST_LIGHT[1] + Math.max(-0.5, Math.min(0.5, y)) * LIGHT_LEAN
    }
    const onLeave = () => {
      target[0] = REST_LIGHT[0]
      target[1] = REST_LIGHT[1]
    }
    canvas.addEventListener("pointermove", onMove)
    canvas.addEventListener("pointerleave", onLeave)

    const onLost = (event: Event) => {
      event.preventDefault()
      setFallback(true)
    }
    canvas.addEventListener("webglcontextlost", onLost)

    // Unpausing or stirring restarts the loop; a pause lets it run out the linger, then stop.
    wake.current = schedule

    refresh()
    return () => {
      wake.current = null
      stop()
      visibilityObserver.disconnect()
      resizeObserver.disconnect()
      document.removeEventListener("visibilitychange", refresh)
      motion.removeEventListener("change", refresh)
      canvas.removeEventListener("pointermove", onMove)
      canvas.removeEventListener("pointerleave", onLeave)
      canvas.removeEventListener("webglcontextlost", onLost)
      renderer.dispose()
      canvas.remove()
    }
  }, [fallback, finish])

  const box: CSSProperties = { width: size, height: size }

  if (fallback) return finish === "gloss" ? <StaticGloss size={size} className={className} /> : <StaticLogo size={size} className={className} />

  return (
    <span
      ref={hostRef}
      aria-hidden
      className={cn("relative inline-block shrink-0 align-middle", className)}
      // The navy underlay shows the shape at once, before the first GL frame. The effect adds the canvas.
      // Gloss draws the waves itself, so it is clipped only to the disc.
      style={{ ...box, ...(finish === "gloss" ? { borderRadius: "50%", overflow: "hidden" } : maskStyle), backgroundColor: "#10133F" }}
    />
  )
}
