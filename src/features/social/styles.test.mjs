// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Plain JavaScript: it reads the style sheet's source from the disk, which the window's types do not know.
import styles from "@romevi/social/styles.json"
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { expect, it } from "vitest"

const ROOT = join(import.meta.dirname, "../../..")

it("has every style and picture the portal's shared UI takes from its host", () => {
  const sheet = readFileSync(join(ROOT, "src/styles.css"), "utf8")
  expect(styles.tokens.filter((token) => !sheet.includes(`${token}:`))).toEqual([])
  expect(styles.utilities.filter((utility) => !sheet.includes(`@utility ${utility} {`))).toEqual([])
  expect(styles.pictures.filter((picture) => !existsSync(join(ROOT, "public", picture)))).toEqual([])
})
