// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it } from "vitest"
import { namesIn } from "./check-runtime-names.mjs"

const lines = (text, rust) => namesIn(text, rust).map(({ line }) => line)

it("finds a runtime's name in code, strings and texts", () => {
  expect(lines('let a = 1;\nif profile.id == "larp" {}\nlet at = "bin/launch.ps1";', true)).toEqual([2, 3])
  expect(lines('hint: "https://x.y // as LARP does",', false)).toEqual([1])
  expect(lines("let quote = '\"'; let runtime = \"vodka\";", true)).toEqual([1])
  expect(lines('let text = r#"a "larp" b"#;', true)).toEqual([1])
})

it("leaves comments and a file's tests alone", () => {
  expect(lines("/// as larp does\n/* vodka\n larp */ let a = 1; // larp", true)).toEqual([])
  expect(lines('fn a() {}\n#[cfg(test)]\npub(crate) mod tests {\n  const A: &str = "larp";\n}\n', true)).toEqual([])
})
