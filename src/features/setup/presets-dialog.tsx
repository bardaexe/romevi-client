// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { confirmPreset } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import type { PlayChoice } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

export function PresetsDialog({ repo, choice, onClose }: { repo: string; choice: PlayChoice; onClose(): void }) {
  const open = useStore((s) => s.open)
  const t = useT()
  const [picked, setPicked] = useState<number | null>(choice.recommended)
  const rows = [{ title: t("dialogs.presets.current"), detail: t("dialogs.presets.currentDetail") }, ...choice.options]
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("dialogs.presets.title")}
      description={t("dialogs.presets.description")}
      footer={
        <>
          <Button
            variant="primary"
            onClick={async () => {
              const next = await run(confirmPreset(repo, picked))
              if (!next) return
              if (next.next === "saves") open({ kind: "saves", repo })
              else onClose()
            }}
          >
            {t("common.continue")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        </>
      }
    >
      <div role="radiogroup" className="space-y-1.5">
        {rows.map((row, i) => {
          const index = i === 0 ? null : i - 1
          return <Choice key={i} selected={picked === index} onSelect={() => setPicked(index)} title={row.title} detail={row.detail} />
        })}
      </div>
    </Dialog>
  )
}

function Choice({ selected, onSelect, title, detail, icon }: { selected: boolean; onSelect(): void; title: string; detail?: string; icon?: React.ReactNode }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={cn(
        "flex w-full cursor-pointer items-center gap-3 rounded-lg border px-3.5 py-3 text-start transition-colors duration-150",
        selected ? "border-accent/50 bg-accent-soft" : "border-line bg-fill-1 hover:bg-fill-2",
      )}
    >
      <span className={cn("grid size-4 shrink-0 place-items-center rounded-full border", selected ? "border-accent bg-accent" : "border-fg-4")}>
        {selected && <span className="size-1.5 rounded-full bg-white" />}
      </span>
      {icon}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-body font-medium text-fg">{title}</span>
        {detail && <span className="block break-words whitespace-normal text-secondary text-fg-3">{detail}</span>}
      </span>
    </button>
  )
}
