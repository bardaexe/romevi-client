// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest"
import { lineFor, switchNames, withLine } from "./switch-lines"

describe("switch guide lines", () => {
  it("reads the names typed, one per line", () => {
    expect(switchNames("KLBF_FPS_CAP=60\n\n VICTORY_RT = 0 \nNO_VALUE")).toEqual(["KLBF_FPS_CAP", "VICTORY_RT", "NO_VALUE"])
  })

  it("adds the other side of an on/off switch, a plain default, or no value", () => {
    expect(lineFor({ name: "KLBF_8GB_SAFE", values: "0|1", default: "0" })).toBe("KLBF_8GB_SAFE=1")
    expect(lineFor({ name: "KLBF_AMBIENT_TILED", values: "0|1", default: "1" })).toBe("KLBF_AMBIENT_TILED=0")
    expect(lineFor({ name: "KLBF_DSTORAGE_CACHE_MB", values: "MB (0 = off)", default: "1536" })).toBe("KLBF_DSTORAGE_CACHE_MB=1536")
    expect(lineFor({ name: "KLBF_FPS_CAP", values: "fps (1..1000)", default: "unset" })).toBe("KLBF_FPS_CAP=")
    expect(lineFor({ name: "KLBF_X", values: "", default: "1/16 of RAM if less" })).toBe("KLBF_X=")
  })

  it("puts an added switch on a line of its own", () => {
    expect(withLine("", "A_B=1")).toBe("A_B=1")
    expect(withLine("X_Y=2\n\n", "A_B=1")).toBe("X_Y=2\nA_B=1")
  })
})
