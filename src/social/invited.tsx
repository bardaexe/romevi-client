// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useState } from "react"
import { takeLink } from "@/api/links"
import { joinServer } from "@/features/servers/connect-link"
import { joinFromDiscord, type SwitchQuestion } from "@/features/servers/discord-join"
import { SwitchDialog } from "@/features/servers/switch-dialog"
import { useT } from "@/i18n"
import { useStore } from "@/state/store"

/**
 * A Join the player pressed in Discord while a game of another launcher runs (src-tauri/src/online/links.rs
 * `invited`): there is no window, so the game opens the overlay and the join goes on here, with the
 * same checks and questions as everywhere.
 */
export function InvitedJoin() {
  const t = useT()
  const invited = useStore((s) => s.snap?.play?.attached?.invited ?? false)
  const [question, setQuestion] = useState<SwitchQuestion | null>(null)

  useEffect(() => {
    if (!invited) return
    // Taking the link ends `invited`, so nothing here may stop with it.
    void (async () => {
      const link = await takeLink().catch(() => null)
      if (!link?.join) return
      useStore.getState().setView("servers")
      const asked = await joinFromDiscord(link.id)
      if (asked) setQuestion(asked)
    })()
  }, [invited])

  if (!question) return null
  return (
    <SwitchDialog
      open
      always
      from={question.from}
      to={question.name}
      close={() => setQuestion(null)}
      confirm={() => {
        setQuestion(null)
        void joinServer(question.id, t("servers.switching", { name: question.name }))
      }}
    />
  )
}
