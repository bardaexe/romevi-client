// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { AnimatePresence, motion, useReducedMotion } from "motion/react"
import { type ReactNode, useEffect, useMemo, useState } from "react"
import { fileSrc } from "@/api/window"
import { type Drift, transformOf, useDrift } from "@/lib/drift"
import { useLook } from "@/state/theme"

/** FNV-1a's 32-bit offset basis, where the name's hash starts. */
const FNV_OFFSET_BASIS = 2166136261
/** FNV-1a's 32-bit prime. */
const FNV_PRIME = 16777619
/** How far apart, in bits of the name's hash, each blob reads its random numbers. */
const BITS_PER_BLOB = 5
/** The steps of a blob's random numbers between 0 and 1. */
const RANDOM_STEPS = 1000
/** How long each of the player's own pictures shows before the next fades in, in milliseconds. */
const PICTURE_INTERVAL_MS = 10000

/**
 * The art behind a project, first match wins: the player's own pictures
 * fading into each other; the project's own picture (its GitHub account's),
 * blown up, blurred and drifting like an album cover behind its tracklist; or
 * soft fields of colour in one of a few palettes picked by the project's name.
 * Original; nothing from any game. Grain and scrims keep the words readable.
 */
const PALETTES = [
  { base: "#1a0b24", blobs: ["#ff3f9e", "#6d3bff", "#ff8a4c"] },
  { base: "#06121f", blobs: ["#18b9d4", "#3b52ff", "#9b3bff"] },
  { base: "#1b0a10", blobs: ["#ff5636", "#ff2f86", "#ffb24a"] },
  { base: "#04161a", blobs: ["#23d69a", "#2a74ff", "#a64bff"] },
  { base: "#120818", blobs: ["#ff3fa4", "#00c2d1", "#6b4bff"] },
] as const

function hash(text: string) {
  let hashValue = FNV_OFFSET_BASIS
  for (let i = 0; i < text.length; i++) hashValue = Math.imul(hashValue ^ text.charCodeAt(i), FNV_PRIME)
  return hashValue >>> 0
}

const GRAIN =
  "url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 0.55 0'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>\")"

type AuroraProps = { seed: string; still?: boolean; pictures?: string[]; art?: string | null }

function AuroraArt({ seed, still, pictures = [], art }: AuroraProps) {
  const [artFailed, setArtFailed] = useState<string | null>(null)
  const reduced = useReducedMotion()
  const seedHash = hash(seed)
  const palette = PALETTES[seedHash % PALETTES.length]
  const moving = !still && !reduced
  const blobs = useMemo(
    () =>
      palette.blobs.map((color, i) => {
        const randomAt = (bitOffset: number) => ((seedHash >>> (i * BITS_PER_BLOB + bitOffset)) % RANDOM_STEPS) / RANDOM_STEPS
        const driftX = (randomAt(11) - 0.5) * 14
        const driftY = (randomAt(13) - 0.5) * 10
        const drift: Drift = { from: { x: 0, y: 0, scale: 1, rotate: 0 }, to: { x: driftX, y: driftY, scale: 1.12, rotate: 0 }, duration: 26 + randomAt(17) * 16 }
        return { color, x: 10 + randomAt(0) * 70, y: 5 + randomAt(3) * 55, size: 55 + randomAt(7) * 30, drift }
      }),
    [seedHash, palette],
  )
  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden" style={{ background: palette.base }} aria-hidden>
      {pictures.length > 0 ? (
        <Pictures paths={pictures} moving={moving} />
      ) : art && artFailed !== art ? (
        <Wash key={art} src={art} moving={moving} onFail={() => setArtFailed(art)} />
      ) : (
        blobs.map((b, i) => <Blob key={`${seed}-${i}`} blob={b} moving={moving} />)
      )}
      {/* Light from above, grain, then the scrims that keep words readable. */}
      <div className="absolute inset-0" style={{ background: "radial-gradient(120% 80% at 70% -10%, rgb(255 255 255 / 0.10), transparent 55%)" }} />
      <div className="absolute inset-0 opacity-[0.09] mix-blend-overlay" style={{ backgroundImage: GRAIN }} />
      <div className="absolute inset-0" style={{ background: "linear-gradient(90deg, rgb(12 11 16 / 0.78) 0%, rgb(12 11 16 / 0.45) 40%, rgb(12 11 16 / 0) 70%)" }} />
      <div className="absolute inset-0" style={{ background: "linear-gradient(180deg, rgb(12 11 16 / 0.35) 0%, rgb(12 11 16 / 0) 22%, rgb(12 11 16 / 0) 55%, rgb(12 11 16 / 0.92) 92%, #0c0b10 100%)" }} />
    </div>
  )
}

type BlobSpec = { color: string; x: number; y: number; size: number; drift: Drift }

/** A soft field of colour. The outer layer drifts (and blends, as it is the one with a transform); the inner fades in. */
function Blob({ blob: blob, moving }: { blob: BlobSpec; moving: boolean }) {
  const ref = useDrift(moving ? blob.drift : null)
  return (
    <div
      ref={ref}
      className="absolute"
      style={{ left: `${blob.x}%`, top: `${blob.y}%`, width: `${blob.size}%`, aspectRatio: "1", translate: "-50% -50%", mixBlendMode: "screen", willChange: "transform" }}
    >
      <motion.div
        className="size-full rounded-full"
        style={{ background: `radial-gradient(circle, ${blob.color} 0%, transparent 62%)`, filter: "blur(48px)" }}
        initial={{ opacity: 0, scale: 0.9 }}
        animate={{ opacity: 0.85, scale: 1 }}
        transition={{ duration: moving ? 0.8 : 0.6 }}
      />
    </div>
  )
}

const WASH_LAYERS = [
  { left: "62%", top: "40%", opacity: 1, drift: { from: { x: 0, y: 0, scale: 3.4, rotate: 0 }, to: { x: 6, y: -5, scale: 3.4 * 1.12, rotate: 10 }, duration: 48 } },
  { left: "24%", top: "72%", opacity: 0.7, drift: { from: { x: 0, y: 0, scale: 3, rotate: 180 }, to: { x: -5, y: 6, scale: 3 * 1.12, rotate: 168 }, duration: 62 } },
] satisfies { left: string; top: string; opacity: number; drift: Drift }[]

function WashLayer({ layer: layer, moving, children }: { layer: (typeof WASH_LAYERS)[number]; moving: boolean; children: ReactNode }) {
  const ref = useDrift(moving ? layer.drift : null)
  return (
    <div
      ref={ref}
      className="absolute"
      style={{ left: layer.left, top: layer.top, width: "44%", height: "56%", translate: "-50% -50%", opacity: layer.opacity, willChange: "transform", transform: transformOf(layer.drift.from) }}
    >
      {children}
    </div>
  )
}

/**
 * One small picture as a field of colour: blurred while small and then scaled
 * up (cheap to draw, and a 256 px picture has nothing finer to show), twice,
 * the second turned over, both drifting on long, unequal loops.
 */
function Wash({ src, moving, onFail }: { src: string; moving: boolean; onFail: () => void }) {
  const [loaded, setLoaded] = useState(false)
  return (
    <motion.div className="absolute inset-0" initial={{ opacity: 0 }} animate={{ opacity: loaded ? 1 : 0 }} transition={{ duration: 1.2, ease: "easeOut" }}>
      {WASH_LAYERS.map((layer, i) => (
        <WashLayer key={i} layer={layer} moving={moving}>
          <img
            src={src}
            alt=""
            draggable={false}
            onLoad={() => setLoaded(true)}
            onError={onFail}
            className="size-full object-cover"
            style={{ filter: "blur(26px) saturate(1.7) brightness(0.9)" }}
          />
        </WashLayer>
      ))}
      {/* Pictures can be white or pale: a veil keeps the wash a mid-tone. */}
      <div className="absolute inset-0 bg-[rgb(12_11_16/0.28)]" />
    </motion.div>
  )
}

function Pictures({ paths, moving }: { paths: string[]; moving: boolean }) {
  const [srcs, setSrcs] = useState<string[]>([])
  const [index, setIndex] = useState(0)
  useEffect(() => {
    void Promise.all(paths.map(fileSrc)).then(setSrcs)
  }, [paths])
  useEffect(() => {
    if (srcs.length < 2 || !moving) return
    const timer = setInterval(() => setIndex((i) => (i + 1) % srcs.length), PICTURE_INTERVAL_MS)
    return () => clearInterval(timer)
  }, [srcs, moving])
  return (
    <AnimatePresence initial={false}>
      {srcs[index] && (
        <motion.img
          key={srcs[index]}
          src={srcs[index]}
          alt=""
          className="absolute inset-0 size-full object-cover"
          initial={{ opacity: 0, scale: 1.04 }}
          animate={{ opacity: 1, scale: moving ? 1.1 : 1.04 }}
          exit={{ opacity: 0 }}
          transition={{ opacity: { duration: 1.6 }, scale: { duration: 12, ease: "linear" } }}
        />
      )}
    </AnimatePresence>
  )
}

/** The ambient glow of the dark look. The light, calm and paws looks stay flat, with no gradients. */
export function Aurora(props: AuroraProps) {
  const look = useLook()
  // The glow is the dark look's, and a dark theme of the player's own with some glass; the rest stay flat.
  const glow = look.builtIn === "dark" || (!look.builtIn && look.spec.base === "dark" && look.spec.glass > 0)
  if (!glow) return <div className="absolute inset-0 bg-ground" />
  return <AuroraArt {...props} />
}
