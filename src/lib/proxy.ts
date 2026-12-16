// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

/** The highest TCP port number. */
const HIGHEST_PORT = 65535

/**
 * Whether `value` is a proxy address the launcher takes: a plain `http://host:port`,
 * IPv6 hosts in brackets included, with no user, password, path or query.
 * The launcher checks the same in `src-tauri/src/proxy.rs` (`valid`).
 */
export function validProxy(value: string): boolean {
  const text = value.trim()
  // The URL parser drops a port that is the scheme's own (80), so read it from the text.
  const port = /:(\d{1,5})\/?$/.exec(text)
  if (!port || Number(port[1]) < 1 || Number(port[1]) > HIGHEST_PORT) return false
  let url: URL
  try {
    url = new URL(text)
  } catch {
    return false
  }
  return (
    url.protocol === "http:" &&
    url.hostname !== "" &&
    url.username === "" &&
    url.password === "" &&
    url.pathname === "/" &&
    !text.includes("?") &&
    !text.includes("#")
  )
}
