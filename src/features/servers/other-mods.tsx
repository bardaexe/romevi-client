// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { holdModsBack } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"

/** The other mods in the game, often none, and the server the player wants to join. */
type Question = { mods: string[]; server: string }
type Shown = {
  question: Question | null
  /** The join waits for the player's answer: told whether they agreed. */
  answer: ((agreed: boolean) => void) | null
}

export const useOtherMods = create<Shown>(() => ({ question: null, answer: null }))

/**
 * A game another launcher started plays its story, and a join restarts it. Asks whether it may; with
 * other mods in it, whether it may without them, as online ROME VI plays alone. Their files stay.
 */
export function askToRestart(question: Question): Promise<boolean> {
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
  if (!question) return null
  return question.mods.length > 0 ? <OtherModsDialog {...question} /> : <RestartDialog server={question.server} />
}

export function RestartDialog({ server }: { server: string }) {
  const t = useT()
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && close(false)}
      title={t("servers.restart.title", { server })}
      description={t("servers.restart.text")}
      footer={
        <>
          <Button variant="primary" onClick={() => void agree()}>{t("servers.restart.confirm")}</Button>
          <Button variant="ghost" onClick={() => close(false)}>{t("common.cancel")}</Button>
        </>
      }
    >
      {null}
    </Dialog>
  )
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
