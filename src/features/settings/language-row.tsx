// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { LanguagePacks, LanguageSelect } from "@/features/shared/language-select"
import { Row } from "@/components/ui/group"
import { useT } from "@/i18n"

export function LanguageRow() {
  const t = useT()
  return (
    <>
      <Row label={t("settings.language.label")} hint={t("settings.language.hint")}>
        <LanguageSelect />
      </Row>
      <Row label={t("settings.language.packs")} hint={t("settings.language.packsHint")}>
        <LanguagePacks />
      </Row>
    </>
  )
}
