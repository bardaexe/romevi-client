// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { holdModsBack } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"

/** The other mods in the game, and the server the player wants to join. */
type Question = { mods: string[]; server: string }
type Shown = {
  question: Question | null
  /** The join waits for the player's answer: told whether they agreed. */
  answer: ((agreed: boolean) => void) | null
}

export const useOtherMods = create<Shown>(() => ({ question: null, answer: null }))

/**
 * A game another launcher started has other mods in it, and online ROME VI plays alone. Asks whether
 * the game may start again without them; their files stay as they are.
 */
export function askOtherMods(question: Question): Promise<boolean> {
  // A join already waiting is answered no: only the newest goes on.
  useOtherMods.getState().answer?.(false)
  return new Promise((resolve) => useOtherMods.setState({ question, answer: resolve }))
}

function close(agreed: boolean) {
  const { answer } = useOtherMods.getState()
  useOtherMods.setState({ question: null, answer: null })
  answer?.(agreed)
}

/** Agrees; a launcher that could not take that says why, and the question stays. */
export async function agree() {
  if ((await run(holdModsBack())) !== undefined) close(true)
}

export function OtherMods() {
  const question = useOtherMods((s) => s.question)
  return question && <OtherModsDialog {...question} />
}

export function OtherModsDialog({ mods, server }: Question) {
  const t = useT()
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && close(false)}
      title={t("servers.otherMods.title")}
      description={t("servers.otherMods.text")}
      className="w-[min(520px,calc(100vw-48px))] [&_footer]:flex-wrap"
      footer={
        <>
          <Button variant="primary" onClick={() => void agree()}>{t("servers.otherMods.restart", { server })}</Button>
          <Button variant="ghost" onClick={() => close(false)}>{t("common.cancel")}</Button>
        </>
      }
    >
      <ul className="max-h-60 space-y-1 overflow-y-auto pb-2" data-selectable>
        {mods.map((name) => (
          <li key={name} className="text-body break-all text-fg-2">{name}</li>
        ))}
      </ul>
      <p className="pb-2 text-secondary text-fg-3">{t("servers.otherMods.back")}</p>
    </Dialog>
  )
}
