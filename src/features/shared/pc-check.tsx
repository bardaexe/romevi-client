// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Row } from "@/components/ui/group"
import { intlLocale, useT } from "@/i18n"
import type { PcCheckReason } from "@/lib/types"
import { useStore } from "@/state/store"

const MS_PER_SECOND = 1000

/** The reasons whose way out is in the PC's firmware settings. */
const IN_FIRMWARE: PcCheckReason[] = ["secure_boot_off", "legacy_boot", "tpm_missing", "tpm_old", "other_loader", "boot_keys"]

/** The line over the server list while this PC is not ready for every protected server. */
export function PcCheckNotice() {
  const t = useT()
  const reason = useStore((s) => s.snap?.brand.pc_check?.reason)
  if (!reason) return null
  return <p className="mb-6 text-secondary text-fg-3">{t("servers.pcCheck.notice", { title: t(`servers.pcCheck.${reason}.title`) })}</p>
}

/** Settings › About: how the check of this PC ended, and what the player can do. */
export function PcCheckRow() {
  const t = useT()
  const check = useStore((s) => s.snap?.brand.pc_check)
  if (!check) return null
  const outcome = check.reason ?? "ready"
  const until = check.pass_until === null ? null : new Date(check.pass_until * MS_PER_SECOND)
  const lines = [
    t(`servers.pcCheck.${outcome}.text`),
    check.reason && IN_FIRMWARE.includes(check.reason) && t("servers.pcCheck.firmware"),
    until && t("servers.pcCheck.pass", { date: until.toLocaleDateString(intlLocale(), { dateStyle: "long" }) }),
    check.memory_integrity === false && t("servers.pcCheck.memoryIntegrity"),
  ]
  return <Row label={t(`servers.pcCheck.${outcome}.title`)} hint={lines.filter(Boolean).map((line) => <p key={String(line)} className="mt-1 first:mt-0">{line}</p>)} />
}
