// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setGameDir } from "@/api/fix"
import { setSettings } from "@/api/settings"
import { AccountGroups } from "@/features/settings/account"
import { ControllerKeysGroup, PsPadsGroup } from "@/features/settings/controller-keys"
import { ModsGroups } from "@/features/settings/mods"
import { PAGE_COLUMN } from "@/lib/layout"
import { cn } from "@/lib/utils"
import { lazy, Suspense, useEffect, useRef, useState } from "react"
import type * as React from "react"
import { FlatGroups, Group } from "@/components/ui/group"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { BackdropPicker } from "./backdrop-picker"
import { ThemeRows } from "./theme-picker"
import { useDraft } from "@/lib/hooks"
import { AboutSection } from "./about-section"
import { GameSection } from "./game-section"
import { GeneralSection } from "./general-section"
import { GraphicsSection } from "./graphics-section"
import { LaunchSection } from "./launch-section"
import { NetworkSection } from "./network-section"
import { VoiceSection } from "./voice-section"
import { StorageSection } from "./storage-section"
import { type SectionId, useCurrentSection } from "./sections"

// Developer mode's settings come in a chunk of their own (most players never open them), fetched
// once the Settings page is idle, so opening the section does not wait.
const loadDeveloperGroups = () => import("@/features/developer/developer-groups")
const DeveloperGroups = lazy(() => loadDeveloperGroups().then((module) => ({ default: module.DeveloperGroups })))

/** How long after the last key the typed game folder is saved, in milliseconds (longer than other fields: a path is checked). */
const GAME_DIR_DRAFT_MS = 600

/** One Settings section as a flat list of rows; the sidebar (SettingsNav) chooses which. */
export function SettingsView() {
  const settings = useSettings()
  // The drafts live here, so a section left before its draft is saved still saves it.
  const [gameDir, setGameDirDraft] = useDraft(settings.game_dir, (v) => void run(setGameDir(v)), GAME_DIR_DRAFT_MS)
  const [args, setArgs] = useDraft(settings.launch_args, (v) => void run(setSettings({ launch_args: v })))
  const [env, setEnv] = useDraft(settings.extra_env, (v) => void run(setSettings({ extra_env: v })))
  const [proxy, setProxy] = useState(settings.proxy_url)
  useEffect(() => setProxy(settings.proxy_url), [settings.proxy_url])

  const current = useCurrentSection()
  const pane = useRef<HTMLDivElement>(null)

  const bodies: Record<SectionId, () => React.ReactNode> = {
    general: () => <GeneralSection />,
    appearance: () => (
      <Group>
        <ThemeRows />
      </Group>
    ),
    background: () => (
      <Group>
        <BackdropPicker />
      </Group>
    ),
    game: () => <GameSection gameDir={gameDir} setGameDirDraft={setGameDirDraft} />,
    graphics: () => <GraphicsSection />,
    launch: () => <LaunchSection args={args} setArgs={setArgs} env={env} setEnv={setEnv} />,
    controller: () => (
      <>
        <PsPadsGroup />
        <ControllerKeysGroup />
      </>
    ),
    voice: () => <VoiceSection />,
    mods: () => <ModsGroups />,
    network: () => <NetworkSection proxy={proxy} setProxy={setProxy} />,
    storage: () => <StorageSection />,
    account: () => <AccountGroups />,
    developer: () => (
      <Suspense fallback={null}>
        <DeveloperGroups />
      </Suspense>
    ),
    about: () => <AboutSection />,
  }
  useEffect(() => {
    if (!("requestIdleCallback" in window)) return void loadDeveloperGroups()
    const handle = window.requestIdleCallback(() => void loadDeveloperGroups())
    return () => window.cancelIdleCallback(handle)
  }, [])
  // A new section starts at its top.
  useEffect(() => {
    pane.current?.scrollTo({ top: 0 })
  }, [current.id])

  return (
    <div ref={pane} id="settings-pane" className="h-full overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6" />
      <FlatGroups>
        <section aria-labelledby="settings-section-title" className={cn(PAGE_COLUMN, "space-y-10 pb-16")}>
          <header>
            <h2 id="settings-section-title" className="font-display text-section font-semibold text-fg">
              {current.label}
            </h2>
            {current.description && <p className="mt-1 max-w-[680px] text-secondary text-fg-3">{current.description}</p>}
          </header>
          {bodies[current.id]()}
        </section>
      </FlatGroups>
    </div>
  )
}
