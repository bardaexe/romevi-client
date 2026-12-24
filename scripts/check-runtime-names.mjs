#!/usr/bin/env node
// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

// Checks that only src-tauri/src/runtime/ names a game runtime or its files: everything else asks
// the runtime's description. It reads code, strings and the texts a player reads; comments, tests,
// the window's mock and the language packs (they follow the English texts) do not count.
//
// What still names one is in scripts/runtime-names.json, by file. A new name, a file that names one
// more often, or an entry that no longer holds fails the check, with the file and the line.
//
//   node scripts/check-runtime-names.mjs           check
//   node scripts/check-runtime-names.mjs --write   write today's state
//   node scripts/check-runtime-names.mjs --list    print every name outside the folder
//
// Exit code: 0 clean, 1 a name too many or an old entry.

import { readFileSync, readdirSync, writeFileSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import { fileURLToPath } from "node:url"

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..")
const KNOWN = join(ROOT, "scripts", "runtime-names.json")
const NAMES = /larp|vodka|launch\.ps1|prepare-shaders\.ps1|nv-profile/gi

const PLACES = [
  { root: "src-tauri/src", ending: /\.rs$/, skip: /^src-tauri\/src\/runtime\/|(^|[/_])tests\.rs$/ },
  { root: "src", ending: /\.tsx?$/, skip: /^src\/dev\/|\.test\.tsx?$/ },
]

function walk(folder, ending) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    return entry.isDirectory() ? walk(path, ending) : ending.test(entry.name) ? [path] : []
  })
}

/**
 * The text with its comments blanked and its lines kept. Strings are kept, so a `//` in one is not
 * a comment; Rust's raw strings and character literals are known.
 */
export function withoutComments(text, rust) {
  const blank = (part) => part.replace(/[^\n]/g, " ")
  const token = rust
    ? /\/\/[^\n]*|\/\*[\s\S]*?\*\/|\bb?r(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"|'(?:\\[^\n]|[^'\\\n])'/g
    : /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`/g
  return text.replace(token, (part) => (part.startsWith("//") || part.startsWith("/*") ? blank(part) : part))
}

/** Rust code up to its `#[cfg(test)]` module, which stands last in a file. */
export function withoutTests(text) {
  const at = text.search(/^#\[cfg\(test\)\]\r?\n(?:pub(?:\(\w+\))? )?mod \w+ \{/m)
  return at < 0 ? text : text.slice(0, at)
}

/** Every name in `text`, with its line. */
export function namesIn(text, rust) {
  const code = withoutComments(rust ? withoutTests(text) : text, rust)
  return code.split("\n").flatMap((line, index) =>
    [...line.matchAll(NAMES)].map((match) => ({ line: index + 1, name: match[0], text: line.trim().slice(0, 140) })),
  )
}

function found() {
  const files = {}
  for (const { root, ending, skip } of PLACES) {
    for (const path of walk(join(ROOT, root), ending)) {
      const name = relative(ROOT, path).replaceAll("\\", "/")
      if (skip.test(name)) continue
      const names = namesIn(readFileSync(path, "utf8"), ending.test("x.rs"))
      if (names.length > 0) files[name] = names
    }
  }
  return files
}

function main() {
  const files = found()
  const counts = Object.fromEntries(Object.keys(files).sort().map((file) => [file, files[file].length]))
  const total = Object.values(counts).reduce((sum, count) => sum + count, 0)
  const print = (file) => files[file].forEach(({ line, text }) => console.log(`  ${file}:${line}: ${text}`))
  if (process.argv.includes("--list")) return Object.keys(counts).forEach(print)
  if (process.argv.includes("--write")) {
    writeFileSync(KNOWN, `${JSON.stringify(counts, null, 2)}\n`)
    return console.log(`runtime names: ${total} in ${Object.keys(counts).length} files written`)
  }
  const known = JSON.parse(readFileSync(KNOWN, "utf8"))
  let bad = false
  for (const [file, count] of Object.entries(counts)) {
    if (count <= (known[file] ?? 0)) continue
    bad = true
    console.log(`${file} names a runtime ${count} times (${known[file] ?? 0} known). Ask src-tauri/src/runtime/ instead:`)
    print(file)
  }
  for (const [file, count] of Object.entries(known)) {
    if ((counts[file] ?? 0) >= count) continue
    bad = true
    console.log(`${file} names a runtime ${counts[file] ?? 0} times now, not ${count}: run this with --write`)
  }
  if (bad) process.exit(1)
  console.log(`runtime names: only the ${total} known ones, in ${Object.keys(counts).length} files`)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main()
