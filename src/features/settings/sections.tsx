// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { create } from "zustand"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { useStore } from "@/state/store"

export type SectionId = "general" | "account" | "appearance" | "background" | "game" | "graphics" | "launch" | "controller" | "voice" | "mods" | "network" | "storage" | "developer" | "about"

export interface SectionInfo {
  id: SectionId
  label: string
  description?: string
}

/** The Settings section on show: chosen in the sidebar, drawn by SettingsView. Not kept between launches. */
export const useSettingsSection = create<{ active: SectionId; setActive(id: SectionId): void }>((set) => ({
  active: "general",
  setActive: (active) => set({ active }),
}))

/** The sections in order, without the ones that have nothing to show here. */
export function useSettingsSections(): SectionInfo[] {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const mods = useStore((s) => !!s.snap?.settings.mods)
  // Mods and Network are developer pages; Developer stays, to show what it needs.
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  // Screenshot mode hides the sections with paths and folders, as it hid their groups before.
  const all: (SectionInfo & { private?: boolean; hidden?: boolean })[] = [
    { id: "general", label: t("settings.nav.general") },
    { id: "account", label: t("settings.account.title"), description: t("settings.account.description") },
    { id: "appearance", label: t("settings.appearance.title"), description: t("settings.appearance.description") },
    { id: "background", label: t("settings.appearance.background") },
    { id: "game", label: t("settings.nav.game"), private: true },
    // The defaults every project starts from; a project's own Graphics tab can change them.
    { id: "graphics", label: t("settings.nav.graphics"), description: t("settings.graphics.description"), private: true },
    { id: "launch", label: t("settings.shaders.title"), description: t("settings.shaders.description"), private: true },
    { id: "controller", label: t("settings.nav.controller") },
    { id: "voice", label: t("settings.voice.title"), description: t("settings.voice.description") },
    // VIctory-NVIDIA's mods folder and controls: a Windows folder, so none elsewhere.
    { id: "mods", label: t("settings.nav.mods"), hidden: !mods || !developer },
    { id: "network", label: t("settings.network.title"), description: t("settings.network.description"), private: true, hidden: !developer },
    { id: "storage", label: t("settings.storage.title"), private: true },
    { id: "developer", label: t("settings.developer.title") },
    { id: "about", label: t("settings.about.title") },
  ]
  return all.filter((x) => !x.hidden && !(screenshot && x.private)).map(({ id, label, description }) => ({ id, label, description }))
}

/** The section on show, or the first one when it is hidden (Screenshot mode). */
export function useCurrentSection(): SectionInfo {
  const shown = useSettingsSections()
  const active = useSettingsSection((s) => s.active)
  return shown.find((x) => x.id === active) ?? shown[0]
}

/**
 * The sidebar's contents on the Settings page: the sections, in the same place and style as the
 * project list (rows from --edge, the fill-2 selection), with a thin accent bar on the current one.
 */
export function SettingsNav() {
  const t = useT()
  const shown = useSettingsSections()
  const current = useCurrentSection()
  const setActive = useSettingsSection((s) => s.setActive)
  const version = useStore((s) => (s.snap ? `${s.snap.brand.name} ${s.snap.version}` : ""))
  return (
    <nav aria-label={t("settings.nav.label")} className="flex h-full flex-col">
      <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto pt-[28px] pb-[24px] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
        <h2 className="pb-[10px] ps-[calc(var(--edge)+6px)] text-[11px] leading-[16px] font-semibold tracking-[0.12em] whitespace-nowrap text-fg-4 uppercase">{t("settings.title")}</h2>
        <ul role="list">
          {shown.map((section) => {
            const on = section.id === current.id
            return (
              <li key={section.id}>
                <button
                  type="button"
                  aria-current={on ? "true" : undefined}
                  aria-controls="settings-pane"
                  onClick={() => setActive(section.id)}
                  className="group relative flex h-[40px] w-full cursor-pointer items-center pe-[20px] ps-[calc(var(--edge)+6px)] text-start outline-none"
                >
                  <span
                    aria-hidden
                    className={cn(
                      "absolute inset-y-[2px] end-[10px] start-[calc(var(--edge)-6px)] rounded-lg transition-colors duration-150 motion-reduce:transition-none",
                      "group-focus-visible:bg-fill-2 group-focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
                      on ? "bg-fill-2" : "group-hover:bg-fill-1",
                    )}
                  />
                  <span
                    aria-hidden
                    className={cn(
                      "absolute inset-y-[11px] start-0 w-[3px] rounded-e-full bg-accent transition-opacity duration-150 motion-reduce:transition-none",
                      on ? "opacity-100" : "opacity-0",
                    )}
                  />
                  <span className={cn("relative truncate text-body", on ? "font-semibold text-fg" : "text-fg/70 group-hover:text-fg")}>{section.label}</span>
                </button>
              </li>
            )
          })}
        </ul>
      </div>
      <p className="shrink-0 pe-[20px] pb-[22px] ps-[calc(var(--edge)+6px)] text-caption text-fg-4">{version}</p>
    </nav>
  )
}
