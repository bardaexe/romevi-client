// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ExternalLink } from "lucide-react"
import { useEffect, useState } from "react"
import { useStore } from "@/state/store"
import additionalTerms from "../../../ADDITIONAL-TERMS.md?raw"
import gplText from "../../../LICENSES/GPL-3.0-or-later.txt?raw"
import romeviText from "../../../LICENSES/ROMEVI-1.0.md?raw"
import noticeText from "../../../NOTICE.md?raw"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"

/**
 * Settings › About › Licenses: what the launcher is licensed under and where the source code of
 * this version is (GPL section 6), the credits (NOTICE.md), the libraries it is built with
 * (THIRD-PARTY-LICENSES.txt, which a release build puts in public/: scripts/third-party-notices.mjs)
 * and the full license texts. The texts are built in, as they are, in English.
 */
export function LicensesDialog({ onClose }: { onClose(): void }) {
  const t = useT()
  const version = useStore((s) => s.snap?.version ?? "")
  const portal = useStore((s) => s.snap?.brand.portal ?? "")
  const libraries = useLibraries()
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("legal.licenses.title")}
      description={t("legal.licenses.summary")}
      className="w-[min(720px,calc(100vw-48px))]"
      footer={
        <>
          <Button variant="primary" onClick={onClose}>{t("common.close")}</Button>
          {portal && (
            <Button variant="ghost" onClick={() => openLink(`${portal}/licenses`)}>
              <ExternalLink /> {t("legal.licenses.openPage")}
            </Button>
          )}
        </>
      }
    >
      <p className="text-body text-fg-2" data-selectable>{t("legal.licenses.source", { version })}</p>
      <div className="mt-4 space-y-2">
        <Text title={t("legal.licenses.notices")} text={noticeText} />
        <Text title={t("legal.licenses.libraries")} text={libraries ?? t("legal.licenses.librariesMissing")} />
        <Text title={t("legal.licenses.gpl")} text={gplText} />
        <Text title={t("legal.licenses.additional")} text={additionalTerms} />
        <Text title={t("legal.licenses.romevi")} text={romeviText} />
      </div>
    </Dialog>
  )
}

/** One text, folded until opened. */
function Text({ title, text }: { title: string; text: string }) {
  return (
    <details className="rounded-md border border-line">
      <summary className="cursor-pointer select-none px-3 py-2 text-body font-medium text-fg">{title}</summary>
      <pre className="max-h-72 overflow-auto whitespace-pre-wrap break-words border-t border-line px-3 py-2 font-mono text-secondary text-fg-2" data-selectable>
        {text}
      </pre>
    </details>
  )
}

/** The built-in list of libraries, or null when this build has none. */
function useLibraries() {
  const [text, setText] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    fetch("/THIRD-PARTY-LICENSES.txt")
      .then((r) => (r.ok ? r.text() : null))
      .then((body) => live && body && !body.trimStart().startsWith("<") && setText(body))
      .catch(() => {})
    return () => {
      live = false
    }
  }, [])
  return text
}
