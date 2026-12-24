// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { create } from "zustand"
import { FlatGroups, Group } from "@/components/ui/group"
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
import { useCompact } from "./compact"

type SettingsTab = "general" | "voice" | "account"

const SECTIONS = [
  { id: "general", labelKey: "club.settings.general", hintKey: "club.settings.generalHint" },
  { id: "voice", labelKey: "club.settings.voice", hintKey: "settings.voice.description" },
  { id: "account", labelKey: "club.settings.account", hintKey: "settings.account.description" },
] as const satisfies readonly { id: SettingsTab; labelKey: Key; hintKey: Key }[]

/** The section on show; the bar's account button opens one too. */
export const useSettingsTab = create<{ tab: SettingsTab; show(tab: SettingsTab): void }>((set) => ({
  tab: "general",
  show: (tab) => set({ tab }),
}))

/**
 * What can be changed while the game plays: ROME VI's own settings, without folders, storage and
 * builds. The settings of the game itself stay in the launcher that starts it.
 */
export function OverlaySettingsView() {
  const t = useT()
  const { tab, show } = useSettingsTab()
  const { compact } = useCompact()
  const current = SECTIONS.find((section) => section.id === tab) ?? SECTIONS[0]
  return (
    <div className={cn("flex h-full", compact && "flex-col")}>
      <nav aria-label={t("club.tabs.settings")} className={cn("shrink-0 border-line", compact ? "flex gap-1 border-b px-3 py-2" : "w-[clamp(152px,17vw,232px)] border-e px-[10px] pt-8")}>
        {SECTIONS.map((section) => (
          <button
            key={section.id}
            type="button"
            aria-current={section === current ? "true" : undefined}
            onClick={() => show(section.id)}
            className={cn("flex h-9 cursor-pointer items-center rounded-lg px-3 text-start text-body", !compact && "mb-1 w-full", section === current ? "bg-fill-2 font-semibold text-fg" : "text-fg/70 hover:bg-fill-1 hover:text-fg")}
          >
            {t(section.labelKey)}
          </button>
        ))}
      </nav>
      <div key={current.id} className="min-h-0 min-w-0 flex-1 overflow-y-auto">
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
            {current.id === "voice" && <VoiceSection />}
            {current.id === "account" && <AccountGroups />}
          </section>
        </FlatGroups>
      </div>
    </div>
  )
}
