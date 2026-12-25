// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { AssetsPromptDialog } from "@/features/servers/assets-prompt"
import { SwitchNotice } from "@/features/servers/connect-link"
import { OtherMods } from "@/features/servers/other-mods"
import { ProfilePromptDialog } from "@/features/servers/profile-prompt"
import { TelemetryNotice } from "@/features/shared/telemetry-notice"
import { InvitedJoin } from "./invited"
import { Notices } from "./notices"

/** What may come over any page: the questions, and the notices. Its code loads after the first picture. */
export function Questions({ shown, ready }: { shown: boolean; ready: boolean }) {
  return (
    <>
      {shown && ready && (
        <>
          <ProfilePromptDialog />
          <AssetsPromptDialog />
          <TelemetryNotice />
          <OtherMods />
          <InvitedJoin />
        </>
      )}
      {/* Also while it is closed: a switch may be refused after the player went back to the game. */}
      <SwitchNotice />
      <Notices shown={shown} />
    </>
  )
}
