#!/usr/bin/env node
// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Checks the launcher's layers (scripts/layers.toml): which module may use which, where
// `tauri::`, system `#[cfg]`s, HTTP agents and processes may stand, and how long files,
// functions and structs may grow. What breaks a rule today is in the baselines
// (scripts/layers-baseline.rust.json and scripts/layers-baseline.ui.json); a new break, a
// number past its baseline, or a baseline entry that no longer happens fails the check.
//
//   node scripts/check-layers.mjs                       check both halves
//   node scripts/check-layers.mjs --only rust|ui        check one half
//   node scripts/check-layers.mjs --write-baseline rust|ui|all
//                                                       write today's state as the baseline
//   node scripts/check-layers.mjs --list                print every finding, baselined or not
//
// Exit code: 0 clean, 1 a rule broken, 2 usage error.

import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs"
import { dirname, join, posix, relative } from "node:path"
import { fileURLToPath } from "node:url"

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..")
const CONFIG = join(ROOT, "scripts", "layers.toml")
const BASELINE = (half) => join(ROOT, "scripts", `layers-baseline.${half}.json`)

// ---------------------------------------------------------------------------------------------
// A small TOML reader: tables, quoted keys, strings, integers, booleans, (nested) arrays.
// ---------------------------------------------------------------------------------------------

export function parseToml(text) {
  const root = {}
  let table = root
  let i = 0
  const n = text.length
  const skipSpace = (newlines) => {
    while (i < n) {
      const c = text[i]
      if (c === "#") while (i < n && text[i] !== "\n") i++
      else if (c === " " || c === "\t" || c === "\r" || (newlines && c === "\n")) i++
      else break
    }
  }
  const key = () => {
    skipSpace(false)
    if (text[i] === '"') return string()
    const start = i
    while (i < n && /[A-Za-z0-9_\-]/.test(text[i])) i++
    if (start === i) throw new Error(`layers.toml: a key expected at ${i}`)
    return text.slice(start, i)
  }
  const dotted = () => {
    const parts = [key()]
    skipSpace(false)
    while (text[i] === ".") {
      i++
      parts.push(key())
      skipSpace(false)
    }
    return parts
  }
  const string = () => {
    i++
    let out = ""
    while (i < n && text[i] !== '"') {
      if (text[i] === "\\") {
        const e = text[++i]
        out += e === "n" ? "\n" : e === "t" ? "\t" : e
      } else out += text[i]
      i++
    }
    i++
    return out
  }
  const value = () => {
    skipSpace(true)
    const c = text[i]
    if (c === '"') return string()
    if (c === "[") {
      i++
      const list = []
      for (;;) {
        skipSpace(true)
        if (text[i] === "]") {
          i++
          return list
        }
        list.push(value())
        skipSpace(true)
        if (text[i] === ",") i++
      }
    }
    const start = i
    while (i < n && /[A-Za-z0-9_.+\-]/.test(text[i])) i++
    const word = text.slice(start, i)
    if (word === "true") return true
    if (word === "false") return false
    if (/^-?\d+$/.test(word)) return Number(word)
    throw new Error(`layers.toml: a value expected at ${start}`)
  }
  for (;;) {
    skipSpace(true)
    if (i >= n) break
    if (text[i] === "[") {
      i++
      const path = dotted()
      i++ // ]
      table = root
      for (const part of path) table = table[part] ??= {}
    } else {
      const path = dotted()
      skipSpace(false)
      i++ // =
      let target = table
      for (const part of path.slice(0, -1)) target = target[part] ??= {}
      target[path.at(-1)] = value()
    }
  }
  return root
}

// ---------------------------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------------------------

function walk(dir, test, out = []) {
  if (!existsSync(dir)) return out
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) walk(path, test, out)
    else if (test(entry.name)) out.push(path)
  }
  return out
}

const rel = (path) => relative(ROOT, path).split("\\").join("/")
const lineAt = (text, index) => text.slice(0, index).split("\n").length

/**
 * The text with comments removed and string contents blanked (newlines kept), so patterns
 * and braces in them are not read as code. Rust: line, block (nested) and doc comments, "..",
 * r#".."#, b"..", char literals ('a', '\n') told apart from lifetimes ('a).
 */
function blankRust(src) {
  let out = ""
  let i = 0
  const n = src.length
  const keepLines = (s) => s.replace(/[^\n]/g, " ")
  while (i < n) {
    const c = src[i]
    const next = src[i + 1]
    if (c === "/" && next === "/") {
      const end = src.indexOf("\n", i)
      const stop = end < 0 ? n : end
      out += keepLines(src.slice(i, stop))
      i = stop
    } else if (c === "/" && next === "*") {
      let depth = 0
      let j = i
      while (j < n) {
        if (src[j] === "/" && src[j + 1] === "*") {
          depth++
          j += 2
        } else if (src[j] === "*" && src[j + 1] === "/") {
          depth--
          j += 2
          if (depth === 0) break
        } else j++
      }
      out += keepLines(src.slice(i, j))
      i = j
    } else if ((c === "r" || (c === "b" && next === "r")) && /^b?r#*"/.test(src.slice(i, i + 40)) && !/[A-Za-z0-9_]/.test(src[i - 1] ?? "")) {
      const m = /^b?r(#*)"/.exec(src.slice(i))
      const close = `"${m[1]}`
      const end = src.indexOf(close, i + m[0].length)
      const stop = end < 0 ? n : end + close.length
      out += m[0] + keepLines(src.slice(i + m[0].length, stop - close.length)) + close
      i = stop
    } else if (c === '"') {
      let j = i + 1
      while (j < n && src[j] !== '"') j += src[j] === "\\" ? 2 : 1
      out += '"' + keepLines(src.slice(i + 1, j)) + '"'
      i = j + 1
    } else if (c === "'") {
      const m = /^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])'/u.exec(src.slice(i, i + 16))
      if (m) {
        out += "'" + keepLines(m[0].slice(1, -1)) + "'"
        i += m[0].length
      } else {
        out += c
        i++
      }
    } else {
      out += c
      i++
    }
  }
  return out
}

/** Line ranges [start, end] (1-based) of `#[cfg(test)]`-only blocks: `mod tests { .. }` and the
 * item under a lone `#[cfg(test)]`. */
function testRanges(lines) {
  const ranges = []
  for (let i = 0; i < lines.length; i++) {
    if (!/^\s*#\[cfg\((?:all\()?test\b/.test(lines[i])) continue
    let j = i + 1
    while (j < lines.length && /^\s*(#\[|\/\/)/.test(lines[j])) j++
    if (j >= lines.length) break
    const indent = /^(\s*)/.exec(lines[j])[1]
    if (/;\s*$/.test(lines[j])) {
      ranges.push([i + 1, j + 1])
      continue
    }
    let k = j
    while (k < lines.length && !(k > j && /^\s*\}[;)]?\s*$/.test(lines[k]) && /^(\s*)/.exec(lines[k])[1] === indent)) k++
    ranges.push([i + 1, k + 1])
    i = k
  }
  return ranges
}

const inRanges = (ranges, line) => ranges.some(([a, b]) => line >= a && line <= b)

/** Items (fn, struct) in rustfmt-formatted code: from their first line to the `}` at their indent. */
function rustItems(lines, kind) {
  const head =
    kind === "fn"
      ? /^(\s*)(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+([A-Za-z0-9_]+)/
      : /^(\s*)(?:pub(?:\([^)]*\))?\s+)?struct\s+([A-Za-z0-9_]+)/
  const items = []
  for (let i = 0; i < lines.length; i++) {
    const m = head.exec(lines[i])
    if (!m) continue
    const indent = m[1]
    // A declaration without a body (a trait's `fn x();`, a unit or tuple struct) is skipped.
    let j = i
    while (j < lines.length && !/\{\s*$/.test(lines[j]) && !/;\s*$/.test(lines[j]) && !/\{.*\}\s*$/.test(lines[j])) j++
    if (j >= lines.length || /;\s*$/.test(lines[j])) continue
    if (/\{.*\}\s*$/.test(lines[j]) && !/\{\s*$/.test(lines[j])) {
      items.push({ name: m[2], start: i + 1, end: j + 1, indent })
      continue
    }
    let k = j + 1
    while (k < lines.length && !(lines[k].startsWith(`${indent}}`) && /^\s*\}/.test(lines[k]) && /^(\s*)/.exec(lines[k])[1] === indent)) k++
    items.push({ name: m[2], start: i + 1, end: k + 1, indent, bodyStart: j + 1 })
  }
  return items
}

// ---------------------------------------------------------------------------------------------
// Rust
// ---------------------------------------------------------------------------------------------

function checkRust(cfg) {
  const conf = cfg.rust
  const srcRoot = join(ROOT, conf.root)
  const findings = { violations: new Set(), sizes: {} }
  const files = walk(srcRoot, (name) => name.endsWith(".rs"))
  const areaOfTop = (top) => conf.legacy?.[top] ?? top
  const layerOf = (area) => conf.layers[area]
  const add = (s) => findings.violations.add(s)

  for (const file of files) {
    const path = relative(srcRoot, file).split("\\").join("/")
    const raw = readFileSync(file, "utf8").replace(/\r\n/g, "\n")
    const code = blankRust(raw)
    const lines = code.split("\n")
    const segs = path.replace(/\.rs$/, "").split("/")
    const top = segs[0] === "main" ? "main" : segs[0]
    const area = areaOfTop(top)
    const layer = layerOf(area)
    if (layer === undefined) add(`unmapped: ${path} (area ${area})`)
    // The module path of this file: src/a/b.rs is a::b, src/a/mod.rs is a.
    const modPath = segs.at(-1) === "mod" ? segs.slice(0, -1) : segs[0] === "main" ? [] : segs
    const testFile = /(^|\/|_)tests?(\.rs$|\/)/.test(path) || /_tests\.rs$/.test(path)
    const tests = testFile ? [[1, lines.length]] : testRanges(lines)

    // Uses of other areas.
    const targets = new Set()
    for (const m of code.matchAll(/\bcrate::([a-z_][a-z0-9_]*)/g)) targets.add(m[1])
    for (const m of code.matchAll(/\bcrate::\{/g)) {
      let depth = 0
      let j = m.index + m[0].length - 1
      const start = j + 1
      for (; j < code.length; j++) {
        if (code[j] === "{") depth++
        else if (code[j] === "}" && --depth === 0) break
      }
      let level = 0
      let item = ""
      for (const ch of code.slice(start, j) + ",") {
        if (ch === "{") level++
        if (ch === "}") level--
        if (ch === "," && level === 0) {
          const name = /^\s*([a-z_][a-z0-9_]*)/.exec(item)
          if (name && name[1] !== "self") targets.add(name[1])
          item = ""
        } else item += ch
      }
    }
    for (const m of code.matchAll(/\b((?:super::)+)([a-z_][a-z0-9_]*)/g)) {
      const ups = m[1].length / "super::".length
      // In a mod.rs or main.rs the file's own module is modPath; `super` from a file's inline
      // `mod tests` is not told apart (it resolves to the file itself, which is fine).
      const base = modPath.slice(0, Math.max(0, modPath.length - ups))
      if (base.length === 0) targets.add(m[2])
    }
    for (const target of targets) {
      if (!(target in conf.legacy) && !(target in conf.layers)) continue
      const tArea = areaOfTop(target)
      if (tArea === area) continue
      const tLayer = layerOf(tArea)
      if (layer === undefined || tLayer === undefined) continue
      if (tLayer > layer) add(`up: ${path} -> ${target} (${area} L${layer} -> ${tArea} L${tLayer})`)
      else if (tLayer === layer && layer === 3 && !(conf.neighbours[area] ?? []).includes(tArea))
        add(`neighbour: ${path} -> ${target} (${area} -> ${tArea})`)
      else if (tLayer === layer && layer < 3) add(`same layer: ${path} -> ${target} (${area} -> ${tArea})`)
    }

    // Rule 4: tauri.
    const tauriOk = conf.tauri.areas.includes(area) || conf.tauri.files.includes(path)
    if (!tauriOk) {
      const count = [...code.matchAll(/\btauri(?:_plugin_[a-z_]+)?::/g)].length
      if (count) add(`tauri: ${path}`)
    }
    // Rule 5: a system's #[cfg] outside platform.
    if (!conf.cfg.areas.includes(area)) {
      let count = 0
      for (const m of code.matchAll(/#!?\[cfg\(([^\]]*)\)\]/g)) {
        if (/\b(windows|unix|target_os)\b/.test(m[1]) && !/\btest\b/.test(m[1])) count++
      }
      if (count) findings.sizes[`cfg: ${path}`] = count
    }
    // Rule 6: use super::* outside a test module.
    let star = 0
    for (const m of code.matchAll(/\buse\s+super::\*/g)) if (!inRanges(tests, lineAt(code, m.index))) star++
    if (star) add(`super-star: ${path}`)
    // Rule 7: HTTP agents and processes.
    const httpOk = conf.http.areas.includes(area) || conf.http.files.includes(path)
    if (!httpOk) {
      const count = [...code.matchAll(/\bAgentBuilder::new\b/g)].length
      if (count) findings.sizes[`http: ${path}`] = count
    }
    const cmdOk = conf.command.areas.includes(area) || conf.command.files.includes(path)
    if (!cmdOk) {
      let count = 0
      for (const m of code.matchAll(/\bCommand::new\b/g)) {
        const line = lineAt(code, m.index)
        if (inRanges(tests, line)) continue
        const near = lines.slice(line - 1, line + 8).join("\n")
        if (!/\bhide_window(_and_hurry)?\b/.test(near)) count++
      }
      if (count) findings.sizes[`command: ${path}`] = count
    }

    // Sizes: production lines, functions, struct fields.
    const testLines = tests.reduce((sum, [a, b]) => sum + (b - a + 1), 0)
    const prod = testFile ? 0 : lines.length - testLines
    if (prod > conf.file_lines) findings.sizes[`file: ${path}`] = prod
    const seen = new Map()
    for (const fn of rustItems(lines, "fn")) {
      if (inRanges(tests, fn.start)) continue
      if (/#\[test\]/.test(lines.slice(Math.max(0, fn.start - 4), fn.start - 1).join("\n"))) continue
      const len = fn.end - fn.start + 1
      const nth = (seen.get(fn.name) ?? 0) + 1
      seen.set(fn.name, nth)
      if (len > conf.fn_lines) findings.sizes[`fn: ${path} ${fn.name}${nth > 1 ? `#${nth}` : ""}`] = len
    }
    for (const st of rustItems(lines, "struct")) {
      if (inRanges(tests, st.start) || !st.bodyStart || conf.struct_exempt.includes(st.name)) continue
      const inner = `${st.indent}    `
      let fields = 0
      for (let l = st.bodyStart; l < st.end - 1; l++) {
        const text = lines[l]
        if (text.startsWith(inner) && !text.startsWith(`${inner} `) && /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:r#)?[a-z_][a-z0-9_]*\s*:/.test(text)) fields++
      }
      if (fields > conf.struct_fields) findings.sizes[`struct: ${path} ${st.name}`] = fields
    }
  }
  return findings
}

// ---------------------------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------------------------

function checkUi(cfg) {
  const conf = cfg.ui
  const srcRoot = join(ROOT, conf.root)
  const findings = { violations: new Set(), sizes: {} }
  const add = (s) => findings.violations.add(s)
  const files = walk(srcRoot, (name) => /\.(ts|tsx)$/.test(name) && !name.endsWith(".d.ts"))
  const areaOf = (path) => {
    const bare = path.replace(/\.(tsx?|css)$/, "")
    for (const [prefix, area] of conf.areas.prefixes) {
      if (!bare.startsWith(prefix) && bare !== prefix.replace(/\/$/, "")) continue
      if (area === "features/*") return `features/${bare.slice(prefix.length).split("/")[0]}`
      return area
    }
    return null
  }
  const layerOf = (area) =>
    area === null ? undefined : conf.layers[area] ?? (area.startsWith("features/") ? conf.layers.features : undefined)
  const isFeature = (area) => area?.startsWith("features/") && area !== "features/shared"

  // The action names, from the golden samples: a component that writes `{ type: "<action>" ...`
  // builds an action by hand (rule 3).
  const actionNames = new Set()
  const golden = join(ROOT, "src-tauri", "tests", "golden", "actions.jsonl")
  if (existsSync(golden)) {
    for (const line of readFileSync(golden, "utf8").split("\n")) {
      if (line.trim()) actionNames.add(JSON.parse(line).type)
    }
  }

  for (const file of files) {
    const path = rel(file)
    const area = areaOf(path)
    const layer = layerOf(area)
    if (layer === undefined) add(`unmapped: ${path}`)
    const text = readFileSync(file, "utf8").replace(/\r\n/g, "\n")
    const code = text.replace(/\/\*[\s\S]*?\*\//g, (s) => s.replace(/[^\n]/g, " ")).replace(/(^|[^:\\])\/\/.*$/gm, "$1")
    // Type-only imports are erased at build time: they may name a type of any layer.
    const typeOnly = new Set()
    for (const m of code.matchAll(/\bimport\s+type\s[^;]*?\bfrom\s*["']([^"']+)["']/g)) typeOnly.add(m[1])
    const specs = new Set()
    for (const m of code.matchAll(/\b(?:from|import)\s*\(?\s*["']([^"']+)["']/g)) specs.add(m[1])
    for (const spec of specs) {
      if (typeOnly.has(spec) && ![...code.matchAll(/\bimport\s+(?!type\b)[^;]*?\bfrom\s*["']([^"']+)["']/g)].some((m) => m[1] === spec))
        continue
      if (spec.startsWith("@tauri-apps/")) {
        if (!conf.tauri.areas.includes(area)) add(`tauri: ${path}`)
        continue
      }
      let target
      if (spec.startsWith("@/")) target = `src/${spec.slice(2)}`
      else if (spec.startsWith(".")) target = posix.normalize(posix.join(posix.dirname(path), spec))
      else continue
      const tArea = areaOf(target)
      if (tArea === "dev" && !conf.dev.areas.includes(area)) {
        add(`dev: ${path} -> ${target}`)
        continue
      }
      if (tArea === area || tArea === null) continue
      const tLayer = layerOf(tArea)
      if (layer === undefined || tLayer === undefined) continue
      if ((conf.forbid[area] ?? []).includes(tArea)) add(`forbidden: ${path} -> ${target} (${area} -> ${tArea})`)
      else if (tLayer > layer) add(`up: ${path} -> ${target} (${area} L${layer} -> ${tArea} L${tLayer})`)
      else if (isFeature(area) && isFeature(tArea) && !(conf.neighbours[area] ?? []).includes(tArea))
        add(`neighbour: ${path} -> ${target} (${area} -> ${tArea})`)
    }
    // Rule 3: action objects written by hand outside the API layer and the mock.
    if (!["api", "dev"].includes(area) && actionNames.size) {
      let count = 0
      for (const m of code.matchAll(/\{\s*type:\s*"([a-z][a-z0-9_]*)"/g)) if (actionNames.has(m[1])) count++
      if (count) findings.sizes[`action-literals: ${path}`] = count
    }
    // Sizes.
    const lines = text.split("\n")
    const exempt = conf.size_exempt.some((p) => path.startsWith(p) || path === p)
    if (!exempt && lines.length > conf.file_lines) findings.sizes[`file: ${path}`] = lines.length
    if (path.endsWith(".tsx")) {
      const head = /^(?:export\s+)?(?:default\s+)?(?:function\s+([A-Z][A-Za-z0-9_]*)\s*[(<]|const\s+([A-Z][A-Za-z0-9_]*)\s*(?::[^=]+)?=\s*(?:memo\(|forwardRef\(|\())/
      for (let i = 0; i < lines.length; i++) {
        const m = head.exec(lines[i])
        if (!m) continue
        let k = i + 1
        while (k < lines.length && !/^[})]/.test(lines[k])) k++
        const len = k - i + 1
        if (len > conf.component_lines) findings.sizes[`component: ${path} ${m[1] ?? m[2]}`] = len
      }
    }
  }
  return findings
}

// ---------------------------------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------------------------------

function toBaseline(findings) {
  const sizes = Object.fromEntries(Object.entries(findings.sizes).sort(([a], [b]) => (a < b ? -1 : 1)))
  return { violations: [...findings.violations].sort(), sizes }
}

function compare(half, findings, baseline) {
  const problems = []
  const known = new Set(baseline.violations)
  for (const v of [...findings.violations].sort()) if (!known.has(v)) problems.push(`new ${v}`)
  for (const v of baseline.violations) if (!findings.violations.has(v)) problems.push(`gone (remove from the baseline): ${v}`)
  for (const [key, value] of Object.entries(findings.sizes)) {
    const was = baseline.sizes[key]
    if (was === undefined) problems.push(`new ${key} = ${value}`)
    else if (value > was) problems.push(`grew ${key}: ${was} -> ${value}`)
  }
  for (const [key, was] of Object.entries(baseline.sizes)) {
    const now = findings.sizes[key]
    if (now === undefined) problems.push(`gone (remove from the baseline): ${key}`)
    else if (now < was) problems.push(`shrank (lower the baseline): ${key}: ${was} -> ${now}`)
  }
  return problems.map((p) => `${half}: ${p}`)
}

function summary(findings) {
  const sizes = Object.entries(findings.sizes)
  const count = (prefix) => sizes.filter(([k]) => k.startsWith(prefix)).length
  return `${findings.violations.size} rule breaks, ${count("file:")} files, ${count("fn:") + count("component:")} functions and ${count("struct:")} structs over their caps`
}

function main() {
  const argv = process.argv.slice(2)
  const valueOf = (flag) => {
    const i = argv.indexOf(flag)
    return i >= 0 ? argv[i + 1] : undefined
  }
  const write = valueOf("--write-baseline")
  const only = valueOf("--only")
  if ((write && !["rust", "ui", "all"].includes(write)) || (only && !["rust", "ui"].includes(only))) {
    console.error("Usage: node scripts/check-layers.mjs [--only rust|ui] [--write-baseline rust|ui|all] [--list]")
    process.exit(2)
  }
  const cfg = parseToml(readFileSync(CONFIG, "utf8"))
  const halves = write ? (write === "all" ? ["rust", "ui"] : [write]) : only ? [only] : ["rust", "ui"]
  let failed = false
  for (const half of halves) {
    const findings = half === "rust" ? checkRust(cfg) : checkUi(cfg)
    if (argv.includes("--list")) {
      for (const v of [...findings.violations].sort()) console.log(`${half}: ${v}`)
      for (const [k, v] of Object.entries(findings.sizes).sort()) console.log(`${half}: ${k} = ${v}`)
    }
    if (write) {
      writeFileSync(BASELINE(half), `${JSON.stringify(toBaseline(findings), null, 2)}\n`)
      console.log(`${half}: baseline written (${summary(findings)})`)
      continue
    }
    const file = BASELINE(half)
    const baseline = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : { violations: [], sizes: {} }
    const problems = compare(half, findings, baseline)
    for (const p of problems) console.error(p)
    if (problems.length) failed = true
    console.log(`${half}: ${problems.length ? "FAIL" : "ok"} (${summary(findings)})`)
  }
  process.exit(failed ? 1 : 0)
}

main()
