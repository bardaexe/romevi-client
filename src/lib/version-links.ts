// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

/** Only link to a genuine GitHub repository and validated commit IDs.
 * Custom hosts and local/ZIP builds do not have a known GitHub history.
 */
export function githubVersionLinks(
  webUrl: string | null,
  built: string | null,
  update: string | null,
) {
  if (!webUrl) return null
  let url: URL
  try {
    url = new URL(webUrl)
  } catch {
    return null
  }
  if (url.origin !== "https://github.com" || url.username || url.password || url.search || url.hash) return null
  const path = url.pathname.replace(/\/$/, "").replace(/\.git$/, "")
  if (!/^\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(path)) return null
  const root = url.origin + path
  const valid = (sha: string | null): sha is string => !!sha && /^[a-f0-9]{7,40}$/i.test(sha)
  return {
    releases: root + "/releases",
    compare: valid(built) && valid(update) && built !== update ? root + "/compare/" + built + "..." + update : null,
  }
}
