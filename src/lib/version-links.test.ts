// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest"
import { githubVersionLinks } from "./version-links"

describe("githubVersionLinks", () => {
  it("compares installed and offered commits", () => {
    expect(githubVersionLinks("https://github.com/example/project", "1234567", "abcdef0")).toEqual({
      releases: "https://github.com/example/project/releases",
      compare: "https://github.com/example/project/compare/1234567...abcdef0",
    })
  })
  it("does not compare unknown, equal or invalid versions", () => {
    for (const [from, to] of [[null, "abcdef0"], ["local", "abcdef0"], ["1234567", "1234567"], ["1234567", "../other"]]) {
      expect(githubVersionLinks("https://github.com/example/project", from, to)?.compare).toBeNull()
    }
  })
  it("rejects non-GitHub links and non-repository paths", () => {
    for (const url of [null, "https://github.com.evil.example/a/b", "http://github.com/a/b", "https://github.com/a/b/issues", "https://user@github.com/a/b"]) {
      expect(githubVersionLinks(url, "1234567", "abcdef0")).toBeNull()
    }
  })
})
