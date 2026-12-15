// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useId, useRef, useState, type CSSProperties } from "react"
import { cn } from "@/lib/utils"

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

const LOGO_PATH =
  "M256 0C397.385 0 512 114.615 512 256C512 397.385 397.385 512 256 512C114.615 512 0 397.385 0 256C0 114.615 114.615 0 256 0ZM187.53 266.057C171.987 266.057 157.206 269.562 143.187 276.571C129.321 283.581 118.044 294.781 109.359 310.171C103.743 320.3 100.041 332.574 98.2529 346.993C96.5986 360.334 107.829 371.2 121.271 371.2C135.049 371.2 145.336 359.626 148.673 346.259C150.564 338.68 153.612 332.67 157.815 328.229C165.891 319.695 176.101 315.429 188.444 315.429C196.673 315.429 204.216 317.486 211.073 321.6C217.93 325.562 226.844 332.343 237.815 341.943C254.577 356.724 269.359 367.467 282.159 374.171C294.959 380.724 309.13 384 324.673 384C340.216 384 354.997 380.495 369.016 373.486C383.035 366.476 394.387 355.276 403.073 339.886C408.811 329.718 412.521 317.389 414.202 302.899C415.745 289.597 404.498 278.857 391.106 278.857C377.243 278.858 366.904 290.561 363.218 303.927C361.421 310.442 358.706 315.952 355.073 320.457C347.454 329.905 337.016 334.629 323.759 334.629C315.53 334.629 308.063 332.647 301.359 328.686C294.806 324.571 285.816 317.714 274.387 308.114C257.473 293.943 242.615 283.429 229.815 276.571C217.168 269.562 203.073 266.057 187.53 266.057ZM187.53 128C171.987 128 157.206 131.505 143.187 138.514C129.321 145.524 118.044 156.724 109.359 172.114C103.743 182.243 100.041 194.517 98.2529 208.935C96.5985 222.276 107.829 233.142 121.271 233.143C135.049 233.143 145.336 221.569 148.673 208.202C150.564 200.623 153.612 194.613 157.815 190.171C165.891 181.638 176.101 177.371 188.444 177.371C196.673 177.371 204.216 179.429 211.073 183.543C217.93 187.505 226.844 194.286 237.815 203.886C254.577 218.667 269.359 229.41 282.159 236.114C294.959 242.667 309.13 245.943 324.673 245.943C340.216 245.943 354.997 242.438 369.016 235.429C383.035 228.419 394.387 217.219 403.073 201.829C408.811 191.661 412.521 179.332 414.202 164.842C415.745 151.539 404.498 140.8 391.106 140.8C377.243 140.8 366.904 152.504 363.218 165.87C361.421 172.385 358.706 177.895 355.073 182.4C347.454 191.848 337.016 196.571 323.759 196.571C315.53 196.571 308.063 194.59 301.359 190.629C294.806 186.514 285.816 179.657 274.387 170.057C257.473 155.886 242.615 145.371 229.815 138.514C217.168 131.505 203.073 128 187.53 128Z"

/** "matte": liquid between clear acrylic faces, the outline cut out by a mask. "gloss": the same
 *  liquid under a domed high-gloss lens with an iridescent sheen, the waves engraved as dark glass. */
export type Finish = "matte" | "gloss"

const LOOP_SECONDS = 20
/** Largest backing-store edge, in device pixels. */
const MAX_BACKING = 1024
/** Resolution of the softened outline the shader reads for the inner rim. */
const FIELD_SIZE = 256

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

const VERT = `
attribute vec2 aPos;
varying vec2 vUv;
void main() {
  vUv = vec2(aPos.x * 0.5 + 0.5, 0.5 - aPos.y * 0.5); // y down, like the SVG
  gl_Position = vec4(aPos, 0.0, 1.0);
}`

const fragSource = (finish: Finish) => `
#extension GL_OES_standard_derivatives : enable
precision highp float;
${finish === "gloss" ? "#define GLOSS 1" : ""}
#define FIELD_N ${FIELD_SIZE}.0
varying vec2 vUv;
uniform float uPhase;   // 0..2pi, one full loop
uniform vec2  uLight;   // specular centre, logo space (0..1, y down)
uniform float uDetail;  // 0 at icon sizes, 1 at hero sizes
uniform float uPx;      // one device pixel in logo space
// r: outline blurred a little, g: blurred a lot (both clamped to the inside);
// b: outline blurred a little, a: blurred a lot (raw, 0.5 on the edge).
uniform sampler2D uField;

vec3 lin(vec3 c) { return pow(c, vec3(2.2)); }

// Ashima / Stefan Gustavson 3D simplex noise (MIT).
vec4 perm(vec4 x) { return mod(((x * 34.0) + 1.0) * x, 289.0); }
float snoise(vec3 v) {
  const vec2 C = vec2(1.0 / 6.0, 1.0 / 3.0);
  vec3 i = floor(v + dot(v, C.yyy));
  vec3 x0 = v - i + dot(i, C.xxx);
  vec3 g = step(x0.yzx, x0.xyz);
  vec3 l = 1.0 - g;
  vec3 i1 = min(g.xyz, l.zxy);
  vec3 i2 = max(g.xyz, l.zxy);
  vec3 x1 = x0 - i1 + C.xxx;
  vec3 x2 = x0 - i2 + 2.0 * C.xxx;
  vec3 x3 = x0 - 1.0 + 3.0 * C.xxx;
  i = mod(i, 289.0);
  vec4 p = perm(perm(perm(i.z + vec4(0.0, i1.z, i2.z, 1.0)) + i.y + vec4(0.0, i1.y, i2.y, 1.0)) + i.x + vec4(0.0, i1.x, i2.x, 1.0));
  vec3 ns = 0.142857142857 * vec3(2.0, 0.5, 1.0) - vec3(0.0, 1.0, 0.0);
  vec4 j = p - 49.0 * floor(p * ns.z * ns.z);
  vec4 x_ = floor(j * ns.z);
  vec4 y_ = floor(j - 7.0 * x_);
  vec4 x = x_ * ns.x + ns.yyyy;
  vec4 y = y_ * ns.x + ns.yyyy;
  vec4 h = 1.0 - abs(x) - abs(y);
  vec4 b0 = vec4(x.xy, y.xy);
  vec4 b1 = vec4(x.zw, y.zw);
  vec4 s0 = floor(b0) * 2.0 + 1.0;
  vec4 s1 = floor(b1) * 2.0 + 1.0;
  vec4 sh = -step(h, vec4(0.0));
  vec4 a0 = b0.xzyw + s0.xzyw * sh.xxyy;
  vec4 a1 = b1.xzyw + s1.xzyw * sh.zzww;
  vec3 p0 = vec3(a0.xy, h.x);
  vec3 p1 = vec3(a0.zw, h.y);
  vec3 p2 = vec3(a1.xy, h.z);
  vec3 p3 = vec3(a1.zw, h.w);
  vec4 norm = inversesqrt(vec4(dot(p0, p0), dot(p1, p1), dot(p2, p2), dot(p3, p3)));
  p0 *= norm.x; p1 *= norm.y; p2 *= norm.z; p3 *= norm.w;
  vec4 m = max(0.6 - vec4(dot(x0, x0), dot(x1, x1), dot(x2, x2), dot(x3, x3)), 0.0);
  m = m * m;
  return 42.0 * dot(m * m, vec4(dot(p0, x0), dot(p1, x1), dot(p2, x2), dot(p3, x3)));
}

// Periodic noise: the sample point travels a closed loop through 3D noise,
// so the field returns exactly to where it started after one phase cycle.
float loopNoise(vec2 p, float r, float seed) {
  return snoise(vec3(p + r * vec2(cos(uPhase), sin(uPhase)), seed + 0.6 * sin(uPhase + seed)));
}

// One pigment body: compact (1 - d^2/R^2)^3 kernel, so bodies stay distinct
// until they touch, then neck together like surface tension.
float ball(vec2 p, vec2 c, float r) {
  vec2 d = p - c;
  float k = max(0.0, 1.0 - dot(d, d) / (r * r));
  return k * k * k;
}

// The pink pigment's mass: a few large pools on closed, whole-harmonic paths,
// plus satellites that wander further so they pinch off and rejoin.
float pools(vec2 p) {
  float t = uPhase;
  float f = 0.0;
  // Large pools hold their territory; they only lean toward each other.
  f += ball(p, vec2(0.27, 0.27) + vec2(0.05 * sin(t + 0.4), 0.04 * cos(t + 1.3)), 0.27);
  f += ball(p, vec2(0.72, 0.68) + vec2(0.05 * cos(t + 2.1), 0.05 * sin(t + 0.2)), 0.30);
  f += 0.9 * ball(p, vec2(0.30, 0.82) + vec2(0.06 * sin(t + 3.9), 0.03 * cos(2.0 * t + 0.8)), 0.22);
  f += 0.9 * ball(p, vec2(0.80, 0.24) + vec2(0.04 * cos(2.0 * t + 1.0), 0.05 * sin(t + 4.4)), 0.20);
  // Satellites travel between them, so they pinch off and rejoin.
  f += ball(p, vec2(0.50, 0.48) + vec2(0.17 * sin(t + 5.0), 0.12 * sin(2.0 * t + 0.3)), 0.12);
  f += ball(p, vec2(0.13, 0.55) + vec2(0.04 * cos(t + 0.9), 0.12 * sin(t + 2.6)), 0.095);
  f += ball(p, vec2(0.58, 0.92) + vec2(0.13 * cos(t + 4.1), 0.03 * sin(2.0 * t + 1.7)), 0.085);
  f += ball(p, vec2(0.91, 0.46) + vec2(0.03 * sin(2.0 * t + 2.2), 0.13 * cos(t + 3.3)), 0.08);
  f += ball(p, vec2(0.52, 0.10) + vec2(0.12 * cos(t + 1.6), 0.03 * sin(t + 5.5)), 0.07);
  return f;
}

#ifndef GLOSS
void main() {
  vec2 uv = vUv;
  vec4 fld = texture2D(uField, uv);
  float near = fld.r;   // ~1 inside, falls to 0 over a few units at the outline
  float wide = fld.g;   // the same, over a much wider band
  // Inward normal of the outline, from the wide field's slope.
  float e = 1.5 / FIELD_N;
  vec2 grad = vec2(
    texture2D(uField, uv + vec2(e, 0.0)).g - texture2D(uField, uv - vec2(e, 0.0)).g,
    texture2D(uField, uv + vec2(0.0, e)).g - texture2D(uField, uv - vec2(0.0, e)).g);
  vec2 nIn = grad / max(length(grad), 1e-4);
  float edge = 1.0 - smoothstep(0.15, 0.95, wide); // 1 at the wall, 0 deep inside

  // Acrylic wall refraction: liquid near a wall looks drawn toward it.
  vec2 p = uv - nIn * 0.03 * edge * edge * uDetail;
  // At icon sizes, show fewer, larger pools: the liquid is seen closer up.
  p = 0.5 + (p - 0.5) * mix(0.62, 1.0, uDetail);

  // Two-level domain warp: the second level folds the first, which stretches
  // pools into the long necks and tendrils of liquid pressed between plates.
  // Low frequencies only: surface tension keeps every contour round.
  vec2 w1 = vec2(loopNoise(p * 1.1, 0.30, 1.7), loopNoise(p * 1.1 + 7.3, 0.30, 9.2));
  vec2 q = p + 0.09 * w1;
  vec2 w2 = vec2(loopNoise(q * 1.8 + 3.1, 0.22, 4.4), loopNoise(q * 1.8 - 5.2, 0.22, 6.1));
  vec2 r = p + 0.06 * w2 + 0.04 * w1;

  vec3 NAVY    = lin(vec3(16.0, 19.0, 63.0) / 255.0);
  vec3 INDIGO  = lin(vec3(36.0, 40.0, 117.0) / 255.0);
  vec3 VIOLET  = lin(vec3(70.0, 65.0, 217.0) / 255.0);
  vec3 MAGENTA = lin(vec3(197.0, 45.0, 120.0) / 255.0);
  vec3 PINK    = lin(vec3(255.0, 100.0, 159.0) / 255.0);

  // Navy body: slow tonal depth, deeper toward the bottom-right.
  float depth = 0.5 + 0.5 * loopNoise(q * 1.2 + 11.0, 0.2, 3.3);
  vec3 col = mix(NAVY, INDIGO, smoothstep(0.3, 1.0, depth) * 0.7);
  col *= mix(1.1, 0.8, smoothstep(0.1, 1.1, dot(uv, vec2(0.6, 0.8))));

  // Middle layer: a thin indigo veil in its own slow current. Translucent, so
  // the navy stays legible through it.
  // Diffuse dye, not a shape: soft-edged, low contrast.
  float vf = loopNoise(r * 1.5 + 21.0, 0.25, 7.7) + 0.2 * w2.x;
  float veil = smoothstep(0.0, 0.55, vf);
  col = mix(col, mix(INDIGO, VIOLET, 0.45), veil * 0.4);

  // Pink pigment: pools plus a little stretched noise for the tendrils.
  float tendril = 0.09 * loopNoise(r * 2.0 + 31.0, 0.25, 2.2);
  float F = pools(r) + tendril;
  float T = 0.3;
  // Distance to the interface in logo units, from the field's slope.
  vec2 gF = vec2(dFdx(F), -dFdy(F)) / uPx;
  float gLen = max(length(gF), 1e-3);
  float sd = (F - T) / gLen;
  // Crisp interface, about one device pixel of antialiasing.
  float inside = smoothstep(-0.8 * uPx, 0.8 * uPx, sd);
  // Meniscus: pressed between plates, a pool is flat except for a narrow
  // curved rim (~18 units).
  // Where two pools merge the slope estimate is unreliable, so a pool that is
  // well above threshold counts as full depth regardless.
  float m = max(clamp(sd / 0.035, 0.0, 1.0), smoothstep(T, T + 0.1, F));
  float thick = 1.0 - (1.0 - m) * (1.0 - m);
  // Broad body depth: pools are fuller toward their middle.
  float body = max(smoothstep(0.0, 0.11, sd), smoothstep(T, T + 0.25, F));
  // The pigment floats a hair above the back plate: a very soft shadow,
  // offset away from the light, separates the two layers.
  float Fs = pools(r - vec2(0.014, 0.02)) + tendril;
  float under = smoothstep(T - 0.16, T + 0.05, Fs) * (1.0 - inside);
  col *= 1.0 - 0.32 * under * mix(0.5, 1.0, uDetail);
  // Lens shading: slope of that dome, lit from the top-left.
  vec2 nF = gF / gLen;                         // points into the pool
  float slope = 2.0 * (1.0 - m) * step(0.0, sd);
  vec3 n = normalize(vec3(-nF * slope * 0.5, 1.0));
  vec3 L = normalize(vec3(-0.55, -0.65, 0.9));
  float lam = clamp(dot(n, L), 0.0, 1.0);

  // Density inside the pool: slow internal variation, so thick pigment is
  // fuller pink and thin pigment leans magenta. No streaks.
  float dens = 0.5 + 0.5 * loopNoise(r * 1.7 + 41.0, 0.2, 5.5);
  // Where the pool runs deeper the pink saturates toward magenta; where it
  // thins it runs lighter and lets more of the navy through.
  float pd = smoothstep(0.15, 0.85, dens);
  vec3 pink = mix(PINK, MAGENTA, 0.25 + 0.5 * pd);
  pink = mix(MAGENTA * 0.95, pink, 0.5 + 0.5 * thick);
  pink = mix(pink * 0.88, pink * 1.06, body);
  // Transmission: the layers behind tint the pigment, lighter veil showing
  // through as a cooler, brighter pink and the deep navy as a darker one.
  float behind = dot(col, vec3(0.2126, 0.7152, 0.0722));
  pink *= mix(1.0, 0.7 + 9.0 * behind, 0.3);
  pink *= 0.8 + 0.3 * lam;
  float alpha = mix(0.6, mix(0.9, 0.8, 1.0 - pd), thick);
  // At icon sizes the shading that gives the pigment depth is too small to read, so let more of
  // the navy through instead; otherwise the pools look like flat stickers.
  alpha *= mix(0.78, 1.0, uDetail);
  col = mix(col, pink, inside * alpha);
  // The dome catches a faint, soft glint on its lit shoulder.
  float glint = pow(clamp(dot(reflect(-L, n), vec3(0.0, 0.0, 1.0)), 0.0, 1.0), 24.0);
  col += vec3(1.0, 0.8, 0.9) * glint * inside * (1.0 - m) * 0.12 * uDetail;

  // Inner shadow from the acrylic walls (lighter on small sizes so the
  // cutouts keep contrast).
  float shade = 1.0 - smoothstep(0.0, 1.0, wide);
  col *= 1.0 - mix(0.22, 0.5, uDetail) * shade;

  // Wall bevel: the wall facing the light catches a thin, soft line.
  vec2 toLight = normalize(vec2(-0.6, -0.8));
  float facing = clamp(dot(-nIn, toLight), 0.0, 1.0);
  float bevel = (1.0 - near) * smoothstep(0.02, 0.35, near);
  col += vec3(0.55, 0.6, 0.85) * bevel * facing * mix(0.10, 0.05, uDetail);

  // Front acrylic face: one broad, soft highlight; a faint answering sheen
  // from the back face. No hard glints.
  vec2 dl = (uv - uLight) * vec2(1.0, 1.35);
  col += vec3(0.8, 0.84, 1.0) * exp(-dot(dl, dl) / 0.04) * 0.06;
  vec2 db = (uv - (1.0 - uLight) * 0.9 - 0.05) * vec2(1.3, 1.0);
  col += vec3(0.5, 0.45, 0.9) * exp(-dot(db, db) / 0.02) * 0.015;

  col = pow(max(col, 0.0), vec3(1.0 / 2.2));
  gl_FragColor = vec4(col, 1.0);
}
#else
// Thin-film interference, held to the brand's end of the spectrum:
// cyan, violet, magenta, pink, and round again (so it can cycle with the loop).
vec3 film(float t) {
  vec3 C0 = vec3(0.10, 0.78, 1.00);
  vec3 C1 = vec3(0.40, 0.20, 1.00);
  vec3 C2 = vec3(1.00, 0.10, 0.60);
  vec3 C3 = vec3(1.00, 0.42, 0.64);
  float s = fract(t) * 4.0;
  vec3 a = s < 1.0 ? C0 : s < 2.0 ? C1 : s < 3.0 ? C2 : C3;
  vec3 b = s < 1.0 ? C1 : s < 2.0 ? C2 : s < 3.0 ? C3 : C0;
  return mix(a, b, smoothstep(0.0, 1.0, fract(s)));
}

// The gloss finish: the same liquid sealed under a domed, high-gloss lens, with
// the two waves engraved through the lens as dark glass channels.
void main() {
  vec2 uv = vUv;
  vec4 fld = texture2D(uField, uv);
  vec2 c = uv * 2.0 - 1.0;        // -1..1 across the disc, y down
  float rr = length(c);
  vec3 V = vec3(0.0, 0.0, 1.0);

  // Light: top-left, leaning with uLight (which follows the pointer).
  vec2 lean = (uLight - 0.5) * 2.0;
  vec3 L = normalize(vec3(lean, 0.8));

  // The lens: a dome, steeper toward the rim.
  float nz = sqrt(max(1.0 - 0.9 * rr * rr, 0.0));
  vec3 nS = normalize(vec3(c * 0.95, nz));

  // --- Engraving ------------------------------------------------------------
  // The waves sit well inside the disc; the outer edge is the clip's job.
  float inner = 1.0 - smoothstep(0.84, 0.9, rr);
  // The channel's edge is the softened outline's 0.5 crossing: about a pixel wide at any size.
  float fw = max(fwidth(fld.b), 1e-4);
  float cut = (1.0 - smoothstep(0.5 - 0.7 * fw, 0.5 + 0.7 * fw, fld.b)) * inner;
  // Wall normals from the widely softened outline: they tilt into the channel.
  float e = 1.0 / FIELD_N;
  vec2 gH = vec2(
    texture2D(uField, uv + vec2(e, 0.0)).a - texture2D(uField, uv - vec2(e, 0.0)).a,
    texture2D(uField, uv + vec2(0.0, e)).a - texture2D(uField, uv - vec2(0.0, e)).a) * inner;
  float wall = clamp(length(gH) * 8.0, 0.0, 1.0);
  vec3 nW = normalize(vec3(-gH * 9.0, 1.0));
  float bev = dot(nW, L) - L.z;   // > 0 where a wall faces the light, < 0 where it faces away

  // --- Liquid -----------------------------------------------------------------
  vec2 p = 0.5 + (uv - 0.5) * mix(0.62, 1.0, uDetail);
  // Seen through the lens, the liquid is drawn in a little toward the rim.
  p = 0.5 + (p - 0.5) * (1.0 - 0.12 * rr * rr);
  vec2 w1 = vec2(loopNoise(p * 1.1, 0.30, 1.7), loopNoise(p * 1.1 + 7.3, 0.30, 9.2));
  vec2 q = p + 0.09 * w1;
  vec2 w2 = vec2(loopNoise(q * 1.8 + 3.1, 0.22, 4.4), loopNoise(q * 1.8 - 5.2, 0.22, 6.1));
  vec2 r = p + 0.06 * w2 + 0.04 * w1;

  vec3 NAVY    = lin(vec3(16.0, 19.0, 63.0) / 255.0);
  vec3 INDIGO  = lin(vec3(36.0, 40.0, 117.0) / 255.0);
  vec3 VIOLET  = lin(vec3(70.0, 65.0, 217.0) / 255.0);
  vec3 MAGENTA = lin(vec3(197.0, 45.0, 120.0) / 255.0);
  vec3 PINK    = lin(vec3(255.0, 100.0, 159.0) / 255.0);

  float depth = 0.5 + 0.5 * loopNoise(q * 1.2 + 11.0, 0.2, 3.3);
  vec3 col = mix(NAVY, INDIGO, smoothstep(0.3, 1.0, depth) * 0.85);
  float vf = loopNoise(r * 1.5 + 21.0, 0.25, 7.7) + 0.2 * w2.x;
  col = mix(col, mix(INDIGO, VIOLET, 0.6), smoothstep(0.0, 0.55, vf) * 0.5);

  float tendril = 0.09 * loopNoise(r * 2.0 + 31.0, 0.25, 2.2);
  float F = pools(r) + tendril;
  float T = 0.3;
  vec2 gF = vec2(dFdx(F), -dFdy(F)) / uPx;
  float gLen = max(length(gF), 1e-3);
  float sd = (F - T) / gLen;
  float inside = smoothstep(-0.8 * uPx, 0.8 * uPx, sd);
  float m = max(clamp(sd / 0.035, 0.0, 1.0), smoothstep(T, T + 0.1, F));
  float thick = 1.0 - (1.0 - m) * (1.0 - m);
  float body = max(smoothstep(0.0, 0.11, sd), smoothstep(T, T + 0.25, F));
  float Fs = pools(r - vec2(0.014, 0.02)) + tendril;
  col *= 1.0 - 0.35 * smoothstep(T - 0.16, T + 0.05, Fs) * (1.0 - inside);

  float pd = smoothstep(0.15, 0.85, 0.5 + 0.5 * loopNoise(r * 1.7 + 41.0, 0.2, 5.5));
  vec3 pink = mix(PINK, MAGENTA, 0.15 + 0.55 * pd);
  pink = mix(MAGENTA * 0.9, pink, 0.5 + 0.5 * thick);
  pink *= mix(0.85, 1.2, body);
  col = mix(col, pink, inside * mix(0.72, 0.95, thick));

  // The pools' wet meniscus bends the lens normal: it carries the gloss.
  vec2 nF = gF / gLen;
  float poolEdge = inside * (1.0 - m);
  vec3 n = normalize(nS + vec3(-nF * 1.5 * poolEdge, 0.0));

  // Lit from the top-left, deeper toward the bottom-right.
  col *= 0.35 + 0.95 * clamp(dot(nS, L), 0.0, 1.0);

  // --- Acid sheen: thin film, strongest at grazing angles and on pool rims ----
  float fres = pow(1.0 - clamp(n.z, 0.0, 1.0), 2.0);
  float th = 1.3 * (1.0 - n.z) + 0.4 * F + 0.12 * w1.x + uPhase / 6.2831853 + dot(c, vec2(0.18, 0.1));
  vec3 iri = film(th);
  float rimSide = smoothstep(-0.2, 0.9, dot(c / max(rr, 1e-3), normalize(vec2(0.62, 0.78))));
  col += iri * clamp(fres * (0.35 + 0.65 * rimSide) + poolEdge * 0.2, 0.0, 1.0) * 0.6;

  // Wet highlights on the pools' curved rims.
  vec3 H = normalize(L + V);
  col += vec3(1.0, 0.88, 0.96) * pow(clamp(dot(n, H), 0.0, 1.0), 140.0) * poolEdge * 1.3;

  // --- The channels: dark navy glass with a lit far wall ------------------------
  vec3 glass = lin(vec3(6.0, 7.0, 30.0) / 255.0) * (0.8 + 0.7 * smoothstep(-0.6, 0.9, dot(c, vec2(0.6, 0.8))));
  col = mix(col, glass, cut);
  // Walls and lips: lit where they face the light, shaded where they face away.
  col *= 1.0 - clamp(-bev * 1.8, 0.0, 0.85) * wall;
  col += mix(vec3(0.75, 0.7, 1.0), iri, 0.3) * clamp(bev, 0.0, 1.0) * 0.9 * wall * cut;
  // A crisp line along the lit edge of each channel.
  float line = 1.0 - smoothstep(0.0, 1.1, abs(fld.b - 0.5) / fw);
  col += vec3(1.0, 0.92, 1.0) * line * clamp(bev * 3.0, 0.0, 1.0) * inner * 0.9;

  // --- Rim: fresnel light along the lower-right edge --------------------------
  float rim = pow(smoothstep(0.72, 0.95, rr), 2.0) * (1.0 - smoothstep(0.95, 0.985, rr));
  col += mix(PINK * 1.3, film(th + 0.3), 0.5) * rim * rimSide * rimSide * 1.7;
  // A thin dark lip at the very edge keeps the disc crisp against bright art.
  col *= 1.0 - 0.75 * smoothstep(0.95, 0.995, rr);

  // --- Front lens: a curved window reflection and a hot specular dot -----------
  // A crescent hugging the top-left rim: sharp-edged, brightest at its outer edge and fading
  // inward. It drifts a little with the loop and the liquid ripples it.
  vec2 dir = normalize(lean);
  vec2 hc = c + nF * 0.012 * poolEdge + 0.012 * vec2(sin(uPhase), cos(2.0 * uPhase));
  float ap = 2.0 * uPx;   // one device pixel in disc units
  float outer = 1.0 - smoothstep(0.885 - ap, 0.885 + ap, length(hc));
  float innerC = smoothstep(0.76 - ap, 0.76 + ap, length(hc + dir * 0.17));
  float span = smoothstep(0.25, 0.75, dot(normalize(hc), dir));
  float fall = smoothstep(0.58, 0.86, dot(hc, dir));
  float win = outer * innerC * span;
  col = mix(col, vec3(1.0, 0.97, 1.0), win * (0.25 + 0.75 * fall) * (1.0 - 0.6 * cut));
  // The hot dot, just inside the crescent.
  vec2 dc = dir * 0.5 + vec2(-dir.y, dir.x) * 0.16;
  float dd = length(hc - dc);
  float rad = mix(0.07, 0.045, uDetail);
  col = mix(col, vec3(1.0), 1.0 - smoothstep(rad - ap, rad + ap, dd));
  col += vec3(1.0, 0.82, 0.95) * exp(-dd * dd / 0.01) * 0.25;

  // Saturation lift so it holds its own on busy art.
  float lum = dot(col, vec3(0.2126, 0.7152, 0.0722));
  col = max(mix(vec3(lum), col, 1.15), 0.0);

  col = pow(min(col, 1.0), vec3(1.0 / 2.2));
  gl_FragColor = vec4(col, 1.0);
}
#endif`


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

function createRenderer(canvas: HTMLCanvasElement, finish: Finish): Renderer | null {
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

/** The no-WebGL mark: the same outline with a still, quiet version of the liquid. */
function StaticLogo({ size, className }: { size: number; className?: string }) {
  const id = `liquid-logo-${useId().replace(/:/g, "")}`
  return (
    <svg aria-hidden width={size} height={size} viewBox="0 0 512 512" className={cn("inline-block shrink-0 align-middle", className)}>
      <defs>
        <linearGradient id={`${id}-base`} x1="0.15" y1="0.1" x2="0.85" y2="0.95">
          <stop offset="0" stopColor="#242875" />
          <stop offset="1" stopColor="#10133F" />
        </linearGradient>
        <radialGradient id={`${id}-pink`} cx="0.68" cy="0.64" r="0.42">
          <stop offset="0" stopColor="#FF649F" stopOpacity="0.9" />
          <stop offset="0.55" stopColor="#C52D78" stopOpacity="0.8" />
          <stop offset="1" stopColor="#C52D78" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={`${id}-sheen`} cx="0.3" cy="0.24" r="0.35">
          <stop offset="0" stopColor="#FFFFFF" stopOpacity="0.12" />
          <stop offset="1" stopColor="#FFFFFF" stopOpacity="0" />
        </radialGradient>
      </defs>
      <path d={LOGO_PATH} fill={`url(#${id}-base)`} />
      <path d={LOGO_PATH} fill={`url(#${id}-pink)`} />
      <path d={LOGO_PATH} fill={`url(#${id}-sheen)`} />
    </svg>
  )
}

/** The two waves alone (the outline's subpaths after the disc). */
const WAVES_PATH = LOGO_PATH.split("Z")
  .slice(1)
  .filter(Boolean)
  .map((d) => `${d}Z`)
  .join("")

/** The no-WebGL gloss mark: a still lens with the waves engraved, a window highlight and a rim light. */
function StaticGloss({ size, className }: { size: number; className?: string }) {
  const id = `liquid-gloss-${useId().replace(/:/g, "")}`
  return (
    <svg aria-hidden width={size} height={size} viewBox="0 0 512 512" className={cn("inline-block shrink-0 align-middle", className)}>
      <defs>
        <radialGradient id={`${id}-base`} cx="0.36" cy="0.3" r="0.8">
          <stop offset="0" stopColor="#3A3FB0" />
          <stop offset="0.55" stopColor="#1A1E5E" />
          <stop offset="1" stopColor="#0A0C2C" />
        </radialGradient>
        <radialGradient id={`${id}-pink`} cx="0.66" cy="0.66" r="0.45">
          <stop offset="0" stopColor="#FF649F" stopOpacity="0.95" />
          <stop offset="0.6" stopColor="#C52D78" stopOpacity="0.8" />
          <stop offset="1" stopColor="#C52D78" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={`${id}-rim`} cx="0.5" cy="0.5" r="0.5">
          <stop offset="0.78" stopColor="#FF649F" stopOpacity="0" />
          <stop offset="0.93" stopColor="#B04CFF" stopOpacity="0.45" />
          <stop offset="1" stopColor="#7FE6FF" stopOpacity="0.85" />
        </radialGradient>
        <linearGradient id={`${id}-rimside`} x1="0.2" y1="0.15" x2="0.85" y2="0.95">
          <stop offset="0.45" stopColor="#fff" stopOpacity="0" />
          <stop offset="1" stopColor="#fff" stopOpacity="1" />
        </linearGradient>
        <mask id={`${id}-rimmask`}>
          <rect width="512" height="512" fill={`url(#${id}-rimside)`} />
        </mask>
        <linearGradient id={`${id}-window`} x1="0.2" y1="0.05" x2="0.45" y2="0.5">
          <stop offset="0" stopColor="#fff" stopOpacity="0.85" />
          <stop offset="1" stopColor="#fff" stopOpacity="0.08" />
        </linearGradient>
      </defs>
      <circle cx="256" cy="256" r="256" fill={`url(#${id}-base)`} />
      <circle cx="256" cy="256" r="256" fill={`url(#${id}-pink)`} />
      <circle cx="256" cy="256" r="256" fill={`url(#${id}-rim)`} mask={`url(#${id}-rimmask)`} />
      {/* The engraving: a lit far wall peeking out below dark glass channels. */}
      <path d={WAVES_PATH} fill="#FF9CC6" opacity="0.85" transform="translate(4 6)" />
      <path d={WAVES_PATH} fill="#06071E" />
      <path d="M86 196 A176 176 0 0 1 250 64 L246 104 A136 136 0 0 0 124 200 Z" fill={`url(#${id}-window)`} />
      <circle cx="176" cy="150" r="13" fill="#fff" />
    </svg>
  )
}
