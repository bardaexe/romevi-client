// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { formatNumber } from "@/i18n"

const BYTES_PER_MEGABYTE = 1024 * 1024

/** A limit we set, which is a round number: "512 MB", where a measured size reads "41.3 MB". */
export function wholeMegabytes(bytes: number): string {
  return `${formatNumber(Math.round(bytes / BYTES_PER_MEGABYTE))} MB`
}
