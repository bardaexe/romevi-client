// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { toast } from "sonner"
import { assetsAnswer } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { formatBytes, formatNumber, Trans, useT } from "@/i18n"
import type { AssetsChoice, AssetsPrompt } from "@/lib/types"
import { useStore } from "@/state/store"

/**
 * A join waits for the player to say whether to download a server's files
 * (src-tauri/src/online/asset_prompt.rs): their size, the server's files in all and the room on
 * the drive. Allow once downloads them this time; Allow for this server also keeps the answer
 * until the server's files grow; Join without them starts the game taking none; Cancel (or
 * closing the dialog) ends the join. The launcher came to the front for it.
 */
export function AssetsPromptDialog() {
  const prompt = useStore((s) => s.snap?.job.assets_prompt ?? null)
  if (!prompt) return null
  return <AssetsDialog key={prompt.id} prompt={prompt} />
}

/** The buttons for `prompt`: a game already on the server has no join to cancel, and its "without them" is "Not now". */
export function choicesFor(prompt: AssetsPrompt): readonly Choice[] {
  return prompt.in_game ? CHOICES.filter((choice) => choice.id !== "cancel").map((choice) => (choice.id === "without" ? { ...choice, id: "notNow" } : choice)) : CHOICES
}

/** A button of the dialog: its words (`servers.assets.<id>`), its look and the answer it sends. */
interface Choice {
  id: "once" | "remember" | "without" | "notNow" | "cancel"
  variant: "primary" | "secondary" | "ghost"
  answer: AssetsChoice
  remember: boolean
}

/** The dialog's buttons, from the end of the footer to its start: Allow once, Allow for this server (kept), Join without them, Cancel. */
export const CHOICES: readonly Choice[] = [
  { id: "once", variant: "primary", answer: "download", remember: false },
  { id: "remember", variant: "secondary", answer: "download", remember: true },
  { id: "without", variant: "ghost", answer: "without", remember: false },
  { id: "cancel", variant: "ghost", answer: "cancel", remember: false },
]

/** One line of sizes: the label, then the value. */
function SizeRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-4 py-1.5 text-body">
      <span className="text-fg-2">{label}</span>
      <span className="font-medium text-fg tabular-nums">{value}</span>
    </div>
  )
}

export function AssetsDialog({ prompt }: { prompt: AssetsPrompt }) {
  const t = useT()
  const [busy, setBusy] = useState(false)

  const send = async (answer: AssetsChoice, remember: boolean) => {
    setBusy(true)
    try {
      await assetsAnswer(prompt.id, answer, remember)
    } catch (error) {
      toast.error(t("servers.assets.failed", { error: String(error) }))
      setBusy(false)
    }
  }
  const tooBig = prompt.free_bytes !== null && prompt.free_bytes < prompt.download_bytes

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && void send("cancel", false)}
      className="w-[min(600px,calc(100vw-48px))]"
      eyebrow={prompt.in_game ? t("servers.assets.eyebrowGame") : t("servers.assets.eyebrow")}
      title={t("servers.assets.title")}
      description={<Trans k="servers.assets.server" values={{ server: prompt.name }} tags={{ b: (s) => <span className="font-semibold text-fg">{s}</span> }} />}
      footer={choicesFor(prompt).map((choice) => (
        <Button key={choice.id} variant={choice.variant} className={choice.id === "cancel" ? "me-auto" : undefined} disabled={busy} onClick={() => void send(choice.answer, choice.remember)}>
          {busy && choice.variant === "primary" && <Spinner />}
          {t(`servers.assets.${choice.id}`)}
        </Button>
      ))}
    >
      <div className="divide-y divide-line">
        <SizeRow label={t("servers.assets.download")} value={t("servers.assets.downloadValue", { size: formatBytes(prompt.download_bytes), files: formatNumber(prompt.files) })} />
        <SizeRow label={t("servers.assets.total")} value={formatBytes(prompt.total_bytes)} />
        {prompt.free_bytes !== null && <SizeRow label={t("servers.assets.free")} value={formatBytes(prompt.free_bytes)} />}
      </div>
      {tooBig && <p className="mt-3 rounded-md border border-warn/35 bg-warn/10 px-3 py-2.5 text-secondary text-warn">{t("servers.assets.noRoom")}</p>}
      <p className="mt-3 text-secondary text-fg-3">{t("servers.assets.what")}</p>
      <p className="mt-2 text-secondary text-fg-3">{t("servers.assets.choices")}</p>
    </Dialog>
  )
}
