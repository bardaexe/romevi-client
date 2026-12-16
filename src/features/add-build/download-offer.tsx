// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, Check } from "lucide-react"
import { useT } from "@/i18n"
import type { DownloadFile, LinkProbe } from "@/lib/types"
import { cn } from "@/lib/utils"

/** Bytes in a megabyte, as file sizes are shown here. */
const BYTES_PER_MIB = 1048576

const CLUE_WEIGHT = { dll: 6, program: 5, cargo: 4, name: 3, key: 3, text: 2 } as const

/** Why a file looks made for one card maker: its strongest clue for the maker it leans to. */
function FileReason({ file }: { file: DownloadFile }) {
  const t = useT()
  if (file.extra) return <>{t("dialogs.import.helper")}</>
  const score = { nvidia: 0, amd: 0, intel: 0 }
  for (const clue of file.clues) score[clue.vendor] += CLUE_WEIGHT[clue.kind]
  const ranked = (Object.keys(score) as (keyof typeof score)[]).sort((a, b) => score[b] - score[a])
  const top = ranked[0]
  if (score[top] === 0) return <>{t("dialogs.import.noMaker")}</>
  if (score[top] === score[ranked[1]]) return <>{t("dialogs.import.severalMakers")}</>
  const clue = file.clues.filter((c) => c.vendor === top).sort((a, b) => CLUE_WEIGHT[b.kind] - CLUE_WEIGHT[a.kind])[0]
  return <>{t(`dialogs.import.why.${clue.kind}`, { maker: t(`dialogs.import.makers.${top}`), detail: clue.detail })}</>
}

/** What a download link offers: its name and version, and its files to choose from. */
export function DownloadOffer({ offer, picked, onPick }: { offer: Extract<LinkProbe, { kind: "download" }>; picked: number | null; onPick(index: number): void }) {
  const t = useT()
  const note =
    offer.decision === "matched" && offer.vendor
      ? t("dialogs.import.matched", { maker: t(`dialogs.import.makers.${offer.vendor}`) })
      : offer.decision === "neutral"
        ? t("dialogs.import.neutral")
        : offer.decision === "unsure"
          ? t("dialogs.import.unsure")
          : offer.decision === "system"
            ? t("dialogs.import.system")
            : null
  // A file made for another card maker can still be added, with a plain warning.
  const file = picked === null ? null : offer.files[picked]
  const offVendor = file?.leans && offer.vendor && file.leans !== offer.vendor ? { file: file.leans, pc: offer.vendor } : null
  return (
    <div className="pt-1">
      <p className="text-body font-medium text-fg">{offer.name}</p>
      <p className="text-caption text-fg-3">
        {offer.version ? t("dialogs.import.from", { host: offer.host, version: offer.version }) : offer.host}
      </p>
      <div role="radiogroup" aria-label={t("dialogs.import.files")} className="mt-3 divide-y divide-line rounded-lg border border-line bg-fill-1">
        {offer.files.map((file, index) => (
          <button
            key={file.url}
            type="button"
            role="radio"
            aria-checked={picked === index}
            onClick={() => onPick(index)}
            className={cn(
              "flex w-full items-start gap-3 px-3 py-2.5 text-start transition-colors duration-150 first:rounded-t-lg last:rounded-b-lg hover:bg-fill-2 focus-visible:outline-none focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
              picked === index && "bg-fill-2",
            )}
          >
            <span className={cn("mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border", picked === index ? "border-accent bg-accent" : "border-line-2")}>
              {picked === index && <Check className="size-3 text-white" strokeWidth={3} />}
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate font-mono text-secondary text-fg">{file.name}</span>
              <span className="block text-caption text-fg-3">
                <FileReason file={file} />
              </span>
            </span>
            <span className="shrink-0 text-caption text-fg-3 tabular-nums">
              {t(`dialogs.import.format.${file.format}`)}
              {file.size !== null && <> · {t("dialogs.import.size", { mb: Math.max(1, Math.round(file.size / BYTES_PER_MIB)) })}</>}
            </span>
          </button>
        ))}
      </div>
      {note && <p className="mt-2 text-caption text-fg-3">{note}</p>}
      {offVendor && (
        <p className="mt-2 flex items-center gap-1.5 text-caption text-warn">
          <AlertTriangle className="size-3.5 shrink-0" />
          {t("dialogs.import.offVendor", { maker: t(`dialogs.import.makers.${offVendor.file}`), pc: t(`dialogs.import.makers.${offVendor.pc}`) })}
        </p>
      )}
    </div>
  )
}
