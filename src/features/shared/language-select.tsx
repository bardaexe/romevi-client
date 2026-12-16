// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Download, Trash2, Upload } from "lucide-react"
import { pickFile, saveFile } from "@/api/dialogs"
import { exportLanguageTemplate, importLanguage, removeLanguage, setLanguage } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Select } from "@/components/ui/select"
import { ENGLISH, languageName, systemLocale, t as translate, useT } from "@/i18n"
import { en } from "@/i18n/messages/en"
import type { LanguageInfo } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** A whole, in %. */
const PERCENT = 100

/**
 * The window's language: the system's (named in its own language), English, or an installed
 * language pack. The launcher keeps the choice (`set_language`) and sends the result as the
 * snapshot's locale. In Settings → Appearance, and on the legal notice so it can be read before
 * agreeing.
 */
export function LanguageSelect({ className }: { className?: string }) {
  const t = useT()
  const choice = useStore((s) => s.snap?.settings.language) ?? "system"
  const packs = useStore((s) => s.snap?.languages) ?? []
  const options = [
    { value: "system", label: t("settings.language.system", { name: languageName(systemLocale()) }) },
    { value: ENGLISH, label: languageName(ENGLISH) },
    ...packs.map((pack) => ({ value: pack.tag, label: pack.name })),
  ]
  return (
    <Select
      label={t("settings.language.label")}
      value={choice}
      options={options}
      className={className}
      onChange={(value) => void run(setLanguage(value === "system" ? null : value))}
    />
  )
}

/** How much of the window's messages there are, counted the way language_pack.rs counts a pack's. */
function countMessages(tree: unknown): number {
  if (typeof tree === "string") return 1
  if (!tree || typeof tree !== "object") return 0
  if (typeof (tree as { other?: unknown }).other === "string") return 1
  return Object.values(tree).reduce<number>((sum, value) => sum + countMessages(value), 0)
}
const WINDOW_TOTAL = countMessages(en)

/** A pack's share of all messages, whole percent. */
export function coverage(pack: LanguageInfo): number {
  const total = WINDOW_TOTAL + pack.launcher_total
  return total ? Math.min(PERCENT, Math.round(((pack.window_count + pack.launcher_count) * PERCENT) / total)) : 0
}

const PACK_FILTER = () => [{ name: translate("settings.language.packType"), extensions: ["json"] }]

/** Settings › Language: make a language from the template, add one, or remove one. */
export function LanguagePacks() {
  const t = useT()
  const packs = useStore((s) => s.snap?.languages) ?? []
  const importPack = async () => {
    const path = await pickFile(t("settings.language.importTitle"), PACK_FILTER())
    if (path) await run(importLanguage(path), t("settings.language.imported"))
  }
  const exportTemplate = async () => {
    // i18n-ignore: a file name
    const path = await saveFile(t("settings.language.templateTitle"), "language-template.json", PACK_FILTER())
    if (path) await run(exportLanguageTemplate(path, en), t("settings.language.templateSaved"))
  }
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-2">
        <Button size="sm" variant="ghost" onClick={() => void importPack()}>
          <Upload /> {t("settings.language.import")}
        </Button>
        <Button size="sm" variant="ghost" onClick={() => void exportTemplate()}>
          <Download /> {t("settings.language.template")}
        </Button>
      </div>
      {packs.length > 0 && (
        <ul className="flex flex-col gap-1">
          {packs.map((pack) => (
            <li key={pack.tag} className="flex items-center justify-between gap-3 text-secondary">
              <span className="min-w-0 truncate">
                {t("settings.language.packRow", { name: pack.name, tag: pack.tag, percent: coverage(pack) })}
              </span>
              <Button
                size="sm"
                variant="ghost"
                aria-label={t("settings.language.remove", { name: pack.name })}
                onClick={() => void run(removeLanguage(pack.tag))}
              >
                <Trash2 />
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
