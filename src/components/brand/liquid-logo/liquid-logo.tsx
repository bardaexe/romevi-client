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
    const f = flow.current
    if (stirred && !f.stirred) f.kick = true
    if (paused && !f.paused) f.pausedAt = performance.now()
    f.speed = speed
    f.stirred = stirred
    f.paused = paused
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
    const r = createRenderer(canvas, finish)
    if (!r) {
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

    const phaseAt = (s: number) => ((s % LOOP_SECONDS) / LOOP_SECONDS) * Math.PI * 2 + phaseOffset
    const still = () => motion.matches || frozen !== null
    const paint = () => r.draw(phaseAt(frozen ?? elapsed), light)

    const asleep = () => {
      const f = flow.current
      return f.paused && performance.now() - f.pausedAt > PAUSE_LINGER_MS
    }

    const frame = (now: number) => {
      raf = 0
      const f = flow.current
      if (f.kick) {
        f.kick = false
        surge = 1
      }
      const dt = last ? Math.min(0.1, (now - last) / 1000) : 0
      last = now
      // Ease toward the wanted pace; a stir adds a surge that dies away in about half a second.
      rate += (f.speed * (f.stirred ? 1.25 : 1) - rate) * (1 - Math.exp(-dt / 0.35))
      surge *= Math.exp(-dt / 0.3)
      elapsed += dt * (rate + 5 * surge * f.speed)
      light[0] += (target[0] - light[0]) * 0.06
      light[1] += (target[1] - light[1]) * 0.06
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

    const io = new IntersectionObserver(([entry]) => {
      onScreen = entry.isIntersecting
      refresh()
    })
    io.observe(canvas)
    const ro = new ResizeObserver(() => {
      r.resize()
      paint()
    })
    ro.observe(canvas)
    document.addEventListener("visibilitychange", refresh)
    motion.addEventListener("change", refresh)

    // The highlight leans a little toward the pointer, like light on a disc
    // tilted in the hand. Only while animating.
    const onMove = (e: PointerEvent) => {
      const b = canvas.getBoundingClientRect()
      const x = (e.clientX - b.left) / b.width - 0.5
      const y = (e.clientY - b.top) / b.height - 0.5
      target[0] = REST_LIGHT[0] + Math.max(-0.5, Math.min(0.5, x)) * 0.18
      target[1] = REST_LIGHT[1] + Math.max(-0.5, Math.min(0.5, y)) * 0.18
    }
    const onLeave = () => {
      target[0] = REST_LIGHT[0]
      target[1] = REST_LIGHT[1]
    }
    canvas.addEventListener("pointermove", onMove)
    canvas.addEventListener("pointerleave", onLeave)

    const onLost = (e: Event) => {
      e.preventDefault()
      setFallback(true)
    }
    canvas.addEventListener("webglcontextlost", onLost)

    // Unpausing or stirring restarts the loop; a pause lets it run out the linger, then stop.
    wake.current = schedule

    refresh()
    return () => {
      wake.current = null
      stop()
      io.disconnect()
      ro.disconnect()
      document.removeEventListener("visibilitychange", refresh)
      motion.removeEventListener("change", refresh)
      canvas.removeEventListener("pointermove", onMove)
      canvas.removeEventListener("pointerleave", onLeave)
      canvas.removeEventListener("webglcontextlost", onLost)
      r.dispose()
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
