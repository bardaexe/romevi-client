// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { type Finish, LOGO_PATH } from "./logo-path"
import { FIELD_SIZE, fragSource, VERT } from "./shaders"

/** Largest backing-store edge, in device pixels. */
const MAX_BACKING = 1024

/** The logo path's view box edge (0 0 512 512). */
const LOGO_VIEWBOX = 512
/** Bytes per pixel in RGBA image data, and the place of each channel. */
const CHANNELS = 4
const RED = 0
const GREEN = 1
const BLUE = 2
const ALPHA = 3
/** The brightest value of a colour channel. */
const CHANNEL_MAX = 255
/** The narrow softening of the outline: blur radius in field pixels, and passes. */
const NARROW_RADIUS = 2
const NARROW_PASSES = 2
/** The wide softening of the outline: blur radius in field pixels, and passes. */
const WIDE_RADIUS = 6
const WIDE_PASSES = 3
/** One triangle that covers the whole canvas (clip-space x, y pairs). */
const SCREEN_TRIANGLE = [-1, -1, 3, -1, -1, 3]
/** Coordinates per vertex: x and y. */
const COORDS_PER_VERTEX = 2
/** The highest device pixel ratio drawn: more buys nothing visible and quadruples the fill. */
const MAX_PIXEL_RATIO = 2
/** The logo's CSS width where fine detail starts to fade in, and over how many pixels it does. */
const DETAIL_FROM_PX = 32
const DETAIL_RANGE_PX = 160

/** Box-blur an alpha field in place, separably, `passes` times (≈ Gaussian). */
function blur(src: Float32Array, size: number, radius: number, passes: number): Float32Array {
  let current = src.slice()
  let scratch = new Float32Array(size * size)
  const span = radius * 2 + 1
  for (let pass = 0; pass < passes; pass++) {
    for (let horizontal = 0; horizontal < 2; horizontal++) {
      for (let line = 0; line < size; line++) {
        let sum = 0
        for (let offset = -radius; offset <= radius; offset++) {
          const i = Math.min(size - 1, Math.max(0, offset))
          sum += horizontal ? current[line * size + i] : current[i * size + line]
        }
        for (let i = 0; i < size; i++) {
          const idx = horizontal ? line * size + i : i * size + line
          scratch[idx] = sum / span
          const add = Math.min(size - 1, i + radius + 1)
          const sub = Math.max(0, i - radius)
          sum += (horizontal ? current[line * size + add] : current[add * size + line]) - (horizontal ? current[line * size + sub] : current[sub * size + line])
        }
      }
      ;[current, scratch] = [scratch, current]
    }
  }
  return current
}

let fieldCache: Uint8Array | null = null
/** The outline rasterised and softened twice: r/g narrow/wide clamped to the inside, b/a the same raw. Built once. */
function outlineField(): Uint8Array | null {
  if (fieldCache) return fieldCache
  const size = FIELD_SIZE
  const fieldCanvas = document.createElement("canvas")
  fieldCanvas.width = fieldCanvas.height = size
  const ctx = fieldCanvas.getContext("2d")
  if (!ctx) return null
  ctx.scale(size / LOGO_VIEWBOX, size / LOGO_VIEWBOX)
  ctx.fill(new Path2D(LOGO_PATH))
  const img = ctx.getImageData(0, 0, size, size).data
  const alpha = new Float32Array(size * size)
  for (let i = 0; i < size * size; i++) alpha[i] = img[i * CHANNELS + ALPHA] / CHANNEL_MAX
  // Blur, then rescale so the inside reads 1: a blurred edge sits at 0.5.
  const narrow = blur(alpha, size, NARROW_RADIUS, NARROW_PASSES)
  const wide = blur(alpha, size, WIDE_RADIUS, WIDE_PASSES)
  const out = new Uint8Array(size * size * CHANNELS)
  for (let i = 0; i < size * size; i++) {
    const inside = alpha[i]
    out[i * CHANNELS + RED] = Math.round(CHANNEL_MAX * Math.min(1, Math.max(0, (narrow[i] - 0.5) * 2)) * inside)
    out[i * CHANNELS + GREEN] = Math.round(CHANNEL_MAX * Math.min(1, Math.max(0, (wide[i] - 0.5) * 2)) * inside)
    out[i * CHANNELS + BLUE] = Math.round(CHANNEL_MAX * narrow[i])
    out[i * CHANNELS + ALPHA] = Math.round(CHANNEL_MAX * wide[i])
  }
  fieldCache = out
  return out
}

type Renderer = { draw: (phase: number, light: [number, number]) => void; resize: () => void; dispose: () => void }

export function createRenderer(canvas: HTMLCanvasElement, finish: Finish): Renderer | null {
  const webgl = canvas.getContext("webgl", {
    alpha: false,
    antialias: false,
    depth: false,
    stencil: false,
    preserveDrawingBuffer: false,
    powerPreference: "low-power",
  })
  // fwidth / dFdx for one-pixel liquid edges; universal on desktop WebGL 1.
  if (!webgl || !webgl.getExtension("OES_standard_derivatives")) return null
  const field = outlineField()
  if (!field) return null

  const compile = (type: number, src: string) => {
    const shader = webgl.createShader(type)
    if (!shader) return null
    webgl.shaderSource(shader, src)
    webgl.compileShader(shader)
    if (!webgl.getShaderParameter(shader, webgl.COMPILE_STATUS)) {
      console.warn("LiquidLogo shader:", webgl.getShaderInfoLog(shader))
      return null
    }
    return shader
  }
  const vertexShader = compile(webgl.VERTEX_SHADER, VERT)
  const fragmentShader = compile(webgl.FRAGMENT_SHADER, fragSource(finish))
  const prog = webgl.createProgram()
  if (!vertexShader || !fragmentShader || !prog) return null
  webgl.attachShader(prog, vertexShader)
  webgl.attachShader(prog, fragmentShader)
  webgl.linkProgram(prog)
  if (!webgl.getProgramParameter(prog, webgl.LINK_STATUS)) return null
  webgl.useProgram(prog)

  const buf = webgl.createBuffer()
  webgl.bindBuffer(webgl.ARRAY_BUFFER, buf)
  webgl.bufferData(webgl.ARRAY_BUFFER, new Float32Array(SCREEN_TRIANGLE), webgl.STATIC_DRAW)
  const aPos = webgl.getAttribLocation(prog, "aPos")
  webgl.enableVertexAttribArray(aPos)
  webgl.vertexAttribPointer(aPos, COORDS_PER_VERTEX, webgl.FLOAT, false, 0, 0)

  const tex = webgl.createTexture()
  webgl.bindTexture(webgl.TEXTURE_2D, tex)
  webgl.texImage2D(webgl.TEXTURE_2D, 0, webgl.RGBA, FIELD_SIZE, FIELD_SIZE, 0, webgl.RGBA, webgl.UNSIGNED_BYTE, field)
  webgl.texParameteri(webgl.TEXTURE_2D, webgl.TEXTURE_MIN_FILTER, webgl.LINEAR)
  webgl.texParameteri(webgl.TEXTURE_2D, webgl.TEXTURE_MAG_FILTER, webgl.LINEAR)
  webgl.texParameteri(webgl.TEXTURE_2D, webgl.TEXTURE_WRAP_S, webgl.CLAMP_TO_EDGE)
  webgl.texParameteri(webgl.TEXTURE_2D, webgl.TEXTURE_WRAP_T, webgl.CLAMP_TO_EDGE)
  webgl.uniform1i(webgl.getUniformLocation(prog, "uField"), 0)

  const uPhase = webgl.getUniformLocation(prog, "uPhase")
  const uLight = webgl.getUniformLocation(prog, "uLight")
  const uDetail = webgl.getUniformLocation(prog, "uDetail")
  const uPx = webgl.getUniformLocation(prog, "uPx")

  const resize = () => {
    const css = canvas.clientWidth || 1
    // More than 2x buys nothing visible here and quadruples the fill.
    const dpr = Math.min(MAX_PIXEL_RATIO, window.devicePixelRatio || 1)
    const backingPixels = Math.max(1, Math.min(MAX_BACKING, Math.round(css * dpr)))
    if (canvas.width !== backingPixels) canvas.width = canvas.height = backingPixels
    webgl.viewport(0, 0, backingPixels, backingPixels)
    webgl.uniform1f(uDetail, Math.min(1, Math.max(0, (css - DETAIL_FROM_PX) / DETAIL_RANGE_PX)))
    webgl.uniform1f(uPx, 1 / backingPixels)
  }
  resize()

  return {
    resize,
    draw(phase, light) {
      webgl.uniform1f(uPhase, phase)
      webgl.uniform2f(uLight, light[0], light[1])
      webgl.drawArrays(webgl.TRIANGLES, 0, SCREEN_TRIANGLE.length / COORDS_PER_VERTEX)
    },
    dispose() {
      webgl.deleteTexture(tex)
      webgl.deleteBuffer(buf)
      webgl.deleteProgram(prog)
      webgl.deleteShader(vertexShader)
      webgl.deleteShader(fragmentShader)
      webgl.getExtension("WEBGL_lose_context")?.loseContext()
    },
  }
}
