// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Wish } from "@/api/types/permissions"
import { useT } from "@/i18n"

/**
 * What the server says it wants something for: its resources' own words, marked as such and shown as plain
 * text. The launcher cut and cleaned them (src-tauri/src/online/wishes.rs); nothing in them is a link.
 */
export function ServerWords({ wish }: { wish: Wish }) {
  const t = useT()
  const said = wish.reasons.filter((one) => one.reason !== "")
  if (said.length === 0) return null
  const more = wish.more + wish.reasons.length - said.length
  return (
    <figure className="mt-2 border-s-2 border-line ps-3">
      <figcaption className="text-caption text-fg-3">{t("servers.permissions.serverSays")}</figcaption>
      {said.map((one) => (
        <blockquote key={one.resource} className="break-words text-secondary text-fg-2">
          <bdi className="font-medium">{one.resource}</bdi>: <span dir="auto">{one.reason}</span>
        </blockquote>
      ))}
      {more > 0 && <p className="text-caption text-fg-3">{t("servers.permissions.more", { count: more })}</p>}
    </figure>
  )
}
