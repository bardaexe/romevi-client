// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import type { GuideSwitch } from "@/lib/types"

/** The names set in a switches text, one `NAME=value` per line. */
export function switchNames(text: string): string[] {
  return text
    .split("\n")
    .map((line) => line.split("=")[0]?.trim() ?? "")
    .filter((name) => name.length > 0)
}

/** The line added for a switch: the other side of an on/off one, its default when that is a plain value, else no value. */
export function lineFor(guideSwitch: Pick<GuideSwitch, "name" | "values" | "default">): string {
  if (guideSwitch.values.trim() === "0|1") return `${guideSwitch.name}=${guideSwitch.default.trim() === "1" ? "0" : "1"}`
  const plain = /^[A-Za-z0-9._-]{1,20}$/.test(guideSwitch.default.trim()) && guideSwitch.default.trim() !== "unset"
  return `${guideSwitch.name}=${plain ? guideSwitch.default.trim() : ""}`
}

/** Appends a line to a switches text, on a line of its own. */
export function withLine(text: string, line: string): string {
  const trimmed = text.replace(/\s+$/, "")
  return trimmed ? `${trimmed}\n${line}` : line
}
