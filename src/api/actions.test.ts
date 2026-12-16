// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest"

// The window and the launcher read the same actions: the samples in
// src-tauri/tests/golden/actions.jsonl (each one read by the launcher's own test) are exactly
// the actions the types name and the api functions send, area and type.

const SAMPLES = import.meta.glob<string>("../../src-tauri/tests/golden/actions.jsonl", { query: "?raw", import: "default", eager: true })
const TYPES = import.meta.glob<string>("./types/*.ts", { query: "?raw", import: "default", eager: true })
const API = import.meta.glob<string>("./*.ts", { query: "?raw", import: "default", eager: true })

function samples(): string[] {
  const text = Object.values(SAMPLES)[0]
  return text
    .split(/\r?\n/)
    .filter((line) => line.trim() !== "")
    .map((line) => {
      const action = JSON.parse(line) as { area: string; type: string }
      return `${action.area}/${action.type}`
    })
    .sort()
}

/** Each `({ area: "x" } & XAction)` of types/actions.ts, with the types of XAction's union. */
function typed(): string[] {
  const union = TYPES["./types/actions.ts"]
  const pairs: string[] = []
  for (const [, area, name] of union.matchAll(/\{ area: "(\w+)" \} & (\w+)\)/g)) {
    const file = Object.values(TYPES).find((text) => text.includes(`export type ${name} =`))
    expect(file, name).toBeDefined()
    const block = file!.split(`export type ${name} =`)[1].split(/\r?\n\r?\n|\nexport /)[0]
    for (const [, type] of block.matchAll(/type: "(\w+)"/g)) pairs.push(`${area}/${type}`)
  }
  return pairs.sort()
}

function sent(): string[] {
  const pairs: string[] = []
  for (const text of Object.values(API)) {
    for (const [, area, type] of text.matchAll(/act\(\{ area: "(\w+)", type: "(\w+)"/g)) pairs.push(`${area}/${type}`)
  }
  return pairs.sort()
}

describe("actions", () => {
  it("the types name exactly the actions the launcher's samples hold", () => {
    expect(typed()).toEqual(samples())
  })

  it("the api functions send each sampled action once", () => {
    expect(sent()).toEqual(samples())
  })
})
