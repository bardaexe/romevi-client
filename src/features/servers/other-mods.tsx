// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { holdModsBack } from "@/api/play"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"

/** The other mods in the game, often none, whether VIper is one of them, the server the player wants to join, whether the game has to
 * restart for it, and why, when the player can do something about that. */
type Question = { mods: string[]; viper: boolean; server: string; restarts: boolean; why: string | null }
type Shown = {
  question: Question | null
  /** The join waits for the player's answer: told whether they agreed. */
  answer: ((agreed: boolean) => void) | null
}

export const useOtherMods = create<Shown>(() => ({ question: null, answer: null }))

/**
 * A game another launcher started plays its story, and a join ends it. Asks whether it may, and whether
 * the game may restart when it has to; with other mods in it, whether it may without them, as online
 * ROME VI plays alone. Their files stay.
 */
export function askToLeaveStory(question: Question): Promise<boolean> {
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
  return question.mods.length > 0 ? <OtherModsDialog {...question} /> : <LeaveStoryDialog {...question} />
}

export function LeaveStoryDialog({ server, restarts, why }: Omit<Question, "mods" | "viper">) {
  const t = useT()
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && close(false)}
      title={restarts ? t("servers.restart.title", { server }) : t("servers.leaveStory.title", { server })}
      description={restarts ? t("servers.restart.text") : t("servers.leaveStory.text")}
      footer={
        <>
          <Button variant="primary" onClick={() => void agree()}>{restarts ? t("servers.restart.confirm") : t("servers.leaveStory.confirm")}</Button>
          <Button variant="ghost" onClick={() => close(false)}>{t("common.cancel")}</Button>
        </>
      }
    >
      {why ? <p className="pb-2 text-secondary text-fg-3">{why}</p> : null}
    </Dialog>
  )
}

export function OtherModsDialog({ mods, viper, server }: Pick<Question, "mods" | "viper" | "server">) {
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
      {viper ? <p className="pb-2 text-secondary text-fg-2">{t("servers.otherMods.viper")}</p> : null}
      <p className="pb-2 text-secondary text-fg-3">{t("servers.otherMods.back")}</p>
    </Dialog>
  )
}
