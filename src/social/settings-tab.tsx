// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { FlatGroups, Group } from "@/components/ui/group"
import { LarpGameSettings } from "@/features/game-settings/larp-game-settings"
import { AccountGroups } from "@/features/settings/account"
import { DiscordRows } from "@/features/settings/general-section"
import { LanguageRow } from "@/features/settings/language-row"
import { OverlayKeyRows } from "@/features/settings/overlay-key"
import { SiteConsentRow } from "@/features/settings/site-consent"
import { VoiceSection } from "@/features/settings/voice-section"
import { TelemetryRow } from "@/features/shared/telemetry-notice"
import { useT, type Key } from "@/i18n"
import { PAGE_COLUMN } from "@/lib/layout"
import { cn } from "@/lib/utils"
import { useJob, useProject } from "@/state/snapshot"

type SettingsTab = "general" | "game" | "voice" | "account"

const SECTIONS = [
  { id: "general", labelKey: "club.settings.general", hintKey: "club.settings.generalHint" },
  { id: "game", labelKey: "club.settings.game", hintKey: "club.settings.gameHint" },
  { id: "voice", labelKey: "club.settings.voice", hintKey: "settings.voice.description" },
  { id: "account", labelKey: "club.settings.account", hintKey: "settings.account.description" },
] as const satisfies readonly { id: SettingsTab; labelKey: Key; hintKey: Key }[]

/** The section on show; the bar's account button opens one too. */
export const useSettingsTab = create<{ tab: SettingsTab; show(tab: SettingsTab): void }>((set) => ({
  tab: "general",
  show: (tab) => set({ tab }),
}))

/**
 * What can be changed while the game plays: the launcher's own settings without folders, storage
 * and builds, and the settings of the game itself, which its runtime takes at once.
 */
export function OverlaySettingsView() {
  const t = useT()
  const { tab, show } = useSettingsTab()
  const job = useJob()
  const project = useProject(job?.running && job.stage_kind === "playing" ? job.repo : null)
  // The game's own settings are of the build that plays.
  const sections = SECTIONS.filter((section) => section.id !== "game" || project?.launch_profile)
  const current = sections.find((section) => section.id === tab) ?? sections[0]
  return (
    <div className="flex h-full">
      <nav aria-label={t("club.tabs.settings")} className="w-[232px] shrink-0 border-e border-line px-[10px] pt-8">
        {sections.map((section) => (
          <button
            key={section.id}
            type="button"
            aria-current={section === current ? "true" : undefined}
            onClick={() => show(section.id)}
            className={cn("mb-1 flex h-9 w-full cursor-pointer items-center rounded-lg px-3 text-start text-body", section === current ? "bg-fill-2 font-semibold text-fg" : "text-fg/70 hover:bg-fill-1 hover:text-fg")}
          >
            {t(section.labelKey)}
          </button>
        ))}
      </nav>
      <div key={current.id} className="min-w-0 flex-1 overflow-y-auto">
        <FlatGroups>
          <section className={cn(PAGE_COLUMN, "space-y-10 pt-8 pb-16")}>
            <header>
              <h2 className="font-display text-section font-semibold text-fg">{t(current.labelKey)}</h2>
              <p className="mt-1 max-w-[680px] text-secondary text-fg-3">{t(current.hintKey)}</p>
            </header>
            {current.id === "general" && (
              <Group>
                <LanguageRow />
                <OverlayKeyRows />
                <TelemetryRow />
                <SiteConsentRow />
                <DiscordRows />
              </Group>
            )}
            {current.id === "game" && project && <LarpGameSettings project={project} />}
            {current.id === "voice" && <VoiceSection />}
            {current.id === "account" && <AccountGroups />}
          </section>
        </FlatGroups>
      </div>
    </div>
  )
}
