// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest"
import { validProxy } from "./proxy"

describe("validProxy", () => {
  it("takes a plain http host and port", () => {
    expect(validProxy("http://127.0.0.1:7890")).toBe(true)
    expect(validProxy(" http://127.0.0.1:7890/ ")).toBe(true)
    expect(validProxy("http://proxy.example:80")).toBe(true)
    expect(validProxy("http://[::1]:80")).toBe(true)
    expect(validProxy("http://[2001:db8::1]:3128")).toBe(true)
  })

  it("refuses anything else", () => {
    for (const value of [
      "",
      "http://[::1]",
      "http://localhost",
      "http://localhost:0",
      "http://localhost:65536",
      "http://user:pass@localhost:7890",
      "http://user@localhost:7890",
      "https://localhost:7890",
      "socks5://localhost:7890",
      "http://localhost:7890/path",
      "http://localhost:7890?a=b",
      "127.0.0.1:7890",
    ]) {
      expect(validProxy(value), value).toBe(false)
    }
  })
})
