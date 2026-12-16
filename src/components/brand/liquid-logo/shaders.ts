// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import type { Finish } from "./logo-path"

/** Resolution of the softened outline the shader reads for the inner rim. */
export const FIELD_SIZE = 256

export const VERT = `
attribute vec2 aPos;
varying vec2 vUv;
void main() {
  vUv = vec2(aPos.x * 0.5 + 0.5, 0.5 - aPos.y * 0.5); // y down, like the SVG
  gl_Position = vec4(aPos, 0.0, 1.0);
}`

export const fragSource = (finish: Finish) => `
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
