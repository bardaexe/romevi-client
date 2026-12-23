#!/usr/bin/env node
// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

// Checks that every npm package the launcher ships, theirs included, is under a license that may
// go into one program with GPL code. The Rust libraries have the same check in
// src-tauri/deny.toml. A package without a license pnpm can name (`SEE LICENSE IN ...`) fails:
// that is how `stream-chat` came in with its vendor's own terms.
//
//   node scripts/check-packages.mjs      exit code 0 clean, 1 a package may not ship

import { execSync } from "node:child_process"
import { pathToFileURL } from "node:url"

/** What may ship: licenses the FSF lists as compatible with the GPL 3, fonts', and ROME VI's own. */
const ALLOWED = new Set(["0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "CC0-1.0", "GPL-3.0-or-later", "ISC", "LicenseRef-ROMEVI-1.0", "MIT", "MPL-2.0", "OFL-1.1", "Unlicense", "Zlib"])

/** Whether an SPDX expression can be kept: one side of an OR, both of an AND. */
export function allowed(expression) {
  const plain = expression.replace(/[()]/g, "")
  return plain.split(" OR ").some((side) => side.split(" AND ").every((license) => ALLOWED.has(license.trim())))
}

/** The packages that may not ship, one line each, of what `pnpm licenses list --json` says. */
export function refused(licenses) {
  return Object.entries(licenses)
    .filter(([license]) => !allowed(license))
    .flatMap(([license, packages]) => packages.map(({ name }) => `${name}: ${license}`))
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const licenses = JSON.parse(execSync("pnpm licenses list --prod --json", { encoding: "utf8" }))
  const count = Object.values(licenses).flat().length
  const wrong = refused(licenses)
  for (const line of wrong) console.error(`${line} (not a license that goes with the GPL)`)
  // An empty answer is a failed look, not a clean one.
  if (wrong.length || !count) {
    console.error(count ? `${wrong.length} package(s) may not ship with the launcher` : "pnpm listed no packages")
    process.exit(1)
  }
  console.log(`packages: ${count}, every license goes with the GPL`)
}
