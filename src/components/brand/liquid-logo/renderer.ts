// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { type Finish, LOGO_PATH } from "./logo-path"
import { FIELD_SIZE, fragSource, VERT } from "./shaders"

/** Largest backing-store edge, in device pixels. */
const MAX_BACKING = 1024

/** Box-blur an alpha field in place, separably, `passes` times (≈ Gaussian). */
function blur(src: Float32Array, n: number, radius: number, passes: number): Float32Array {
  let a = src.slice()
  let b = new Float32Array(n * n)
  const span = radius * 2 + 1
  for (let pass = 0; pass < passes; pass++) {
    for (let horizontal = 0; horizontal < 2; horizontal++) {
      for (let line = 0; line < n; line++) {
        let sum = 0
        for (let k = -radius; k <= radius; k++) {
          const i = Math.min(n - 1, Math.max(0, k))
          sum += horizontal ? a[line * n + i] : a[i * n + line]
        }
        for (let i = 0; i < n; i++) {
          const idx = horizontal ? line * n + i : i * n + line
          b[idx] = sum / span
          const add = Math.min(n - 1, i + radius + 1)
          const sub = Math.max(0, i - radius)
          sum += (horizontal ? a[line * n + add] : a[add * n + line]) - (horizontal ? a[line * n + sub] : a[sub * n + line])
        }
      }
      ;[a, b] = [b, a]
    }
  }
  return a
}

let fieldCache: Uint8Array | null = null
/** The outline rasterised and softened twice: r/g narrow/wide clamped to the inside, b/a the same raw. Built once. */
function outlineField(): Uint8Array | null {
  if (fieldCache) return fieldCache
  const n = FIELD_SIZE
  const c = document.createElement("canvas")
  c.width = c.height = n
  const ctx = c.getContext("2d")
  if (!ctx) return null
  ctx.scale(n / 512, n / 512)
  ctx.fill(new Path2D(LOGO_PATH))
  const img = ctx.getImageData(0, 0, n, n).data
  const alpha = new Float32Array(n * n)
  for (let i = 0; i < n * n; i++) alpha[i] = img[i * 4 + 3] / 255
  // Blur, then rescale so the inside reads 1: a blurred edge sits at 0.5.
  const narrow = blur(alpha, n, 2, 2)
  const wide = blur(alpha, n, 6, 3)
  const out = new Uint8Array(n * n * 4)
  for (let i = 0; i < n * n; i++) {
    const inside = alpha[i]
    out[i * 4] = Math.round(255 * Math.min(1, Math.max(0, (narrow[i] - 0.5) * 2)) * inside)
    out[i * 4 + 1] = Math.round(255 * Math.min(1, Math.max(0, (wide[i] - 0.5) * 2)) * inside)
    out[i * 4 + 2] = Math.round(255 * narrow[i])
    out[i * 4 + 3] = Math.round(255 * wide[i])
  }
  fieldCache = out
  return out
}

type Renderer = { draw: (phase: number, light: [number, number]) => void; resize: () => void; dispose: () => void }

export function createRenderer(canvas: HTMLCanvasElement, finish: Finish): Renderer | null {
  const gl = canvas.getContext("webgl", {
    alpha: false,
    antialias: false,
    depth: false,
    stencil: false,
    preserveDrawingBuffer: false,
    powerPreference: "low-power",
  })
  // fwidth / dFdx for one-pixel liquid edges; universal on desktop WebGL 1.
  if (!gl || !gl.getExtension("OES_standard_derivatives")) return null
  const field = outlineField()
  if (!field) return null

  const compile = (type: number, src: string) => {
    const s = gl.createShader(type)
    if (!s) return null
    gl.shaderSource(s, src)
    gl.compileShader(s)
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      console.warn("LiquidLogo shader:", gl.getShaderInfoLog(s))
      return null
    }
    return s
  }
  const vs = compile(gl.VERTEX_SHADER, VERT)
  const fs = compile(gl.FRAGMENT_SHADER, fragSource(finish))
  const prog = gl.createProgram()
  if (!vs || !fs || !prog) return null
  gl.attachShader(prog, vs)
  gl.attachShader(prog, fs)
  gl.linkProgram(prog)
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null
  gl.useProgram(prog)

  const buf = gl.createBuffer()
  gl.bindBuffer(gl.ARRAY_BUFFER, buf)
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
  const aPos = gl.getAttribLocation(prog, "aPos")
  gl.enableVertexAttribArray(aPos)
  gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, 0, 0)

  const tex = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, tex)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, FIELD_SIZE, FIELD_SIZE, 0, gl.RGBA, gl.UNSIGNED_BYTE, field)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  gl.uniform1i(gl.getUniformLocation(prog, "uField"), 0)

  const uPhase = gl.getUniformLocation(prog, "uPhase")
  const uLight = gl.getUniformLocation(prog, "uLight")
  const uDetail = gl.getUniformLocation(prog, "uDetail")
  const uPx = gl.getUniformLocation(prog, "uPx")

  const resize = () => {
    const css = canvas.clientWidth || 1
    // More than 2x buys nothing visible here and quadruples the fill.
    const dpr = Math.min(2, window.devicePixelRatio || 1)
    const px = Math.max(1, Math.min(MAX_BACKING, Math.round(css * dpr)))
    if (canvas.width !== px) canvas.width = canvas.height = px
    gl.viewport(0, 0, px, px)
    gl.uniform1f(uDetail, Math.min(1, Math.max(0, (css - 32) / 160)))
    gl.uniform1f(uPx, 1 / px)
  }
  resize()

  return {
    resize,
    draw(phase, light) {
      gl.uniform1f(uPhase, phase)
      gl.uniform2f(uLight, light[0], light[1])
      gl.drawArrays(gl.TRIANGLES, 0, 3)
    },
    dispose() {
      gl.deleteTexture(tex)
      gl.deleteBuffer(buf)
      gl.deleteProgram(prog)
      gl.deleteShader(vs)
      gl.deleteShader(fs)
      gl.getExtension("WEBGL_lose_context")?.loseContext()
    },
  }
}
