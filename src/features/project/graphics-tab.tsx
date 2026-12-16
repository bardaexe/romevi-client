// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setProjectGraphics, setProjectKeepGameSettings } from "@/api/launch"
import { Group, Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { ChevronRight } from "lucide-react"
import { useState } from "react"
import { ReshadeGroup, ReshadePackages } from "@/features/mods/reshade-group"
import { useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { LarpGameSettings } from "@/features/game-settings/larp-game-settings"
import { isChannel } from "@/lib/utils"
import type { Graphics, Project } from "@/lib/types"
import { GraphicsGroups, RuntimeGroup } from "@/features/shared/graphics-groups"

export function GraphicsTab({ project: p }: { project: Project }) {
  const t = useT()
  if (p.standalone && !p.launch_profile) {
    return <p className="text-body text-fg-3">{t("library.graphics.standalone")}</p>
  }
  const g = p.launch.graphics
  const set = (graphics: Graphics) => void run(setProjectGraphics(p.repo, graphics))
  // A build with its own launch profile (larp) takes only the console and its own options.
  if (p.launch_profile) return <ProfileGraphics project={p} />
  return (
    <div className="space-y-8">
      <Group>
        <Row label={t("library.graphics.useDefaults")} hint={p.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
          <Switch
            checked={!p.launch.graphics_override}
            onCheckedChange={(on) => void run(setProjectGraphics(p.repo, on ? null : g))}
            aria-label={t("library.graphics.useDefaults")}
          />
        </Row>
        <Row label={t("library.graphics.keepGame")} hint={t("library.graphics.keepGameHint")}>
          <Switch
            checked={p.launch.keep_game_settings}
            onCheckedChange={(value) => void run(setProjectKeepGameSettings(p.repo, value))}
            aria-label={t("library.graphics.keepGame")}
          />
        </Row>
      </Group>
      <GraphicsGroups graphics={g} onChange={set} />
    </div>
  )
}

/** A build with a launch profile (larp): the console, the profile's options, and ReShade on Windows. */
function ProfileGraphics({ project: p }: { project: Project }) {
  const t = useT()
  const [packages, setPackages] = useState(false)
  const [gameSettings, setGameSettings] = useState(false)
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  const g = p.launch.graphics
  const set = (graphics: Graphics) => void run(setProjectGraphics(p.repo, graphics))
  if (packages && p.reshade) return <ReshadePackages project={p} back={() => setPackages(false)} />
  // A ROME VI build: this tab is its Game settings, in sub-sections. The launch profile's own
  // options (larp's start) do not reach its launch.ps1: Developer mode only.
  if (isChannel(p.repo)) {
    return (
      <LarpGameSettings
        project={p}
        effects={p.reshade && <ReshadeGroup project={p} openPackages={() => setPackages(true)} />}
        advanced={
          developer && (
            <>
              <Group>
                <Row label={t("library.graphics.useDefaults")} hint={p.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
                  <Switch
                    checked={!p.launch.graphics_override}
                    onCheckedChange={(on) => void run(setProjectGraphics(p.repo, on ? null : g))}
                    aria-label={t("library.graphics.useDefaults")}
                  />
                </Row>
              </Group>
              <RuntimeGroup graphics={g} onChange={set} repo={p.installed ? p.repo : undefined} />
            </>
          )
        }
      />
    )
  }
  if (gameSettings) return <LarpGameSettings project={p} back={() => setGameSettings(false)} />
  return (
    <div className="space-y-8">
      <Group>
        <button type="button" onClick={() => setGameSettings(true)} className="group block w-full cursor-pointer text-start">
          <Row label={t("larp.row")} hint={t("larp.rowHint")}>
            <ChevronRight className="size-4 text-fg-4 group-hover:text-fg rtl:rotate-180" aria-hidden />
          </Row>
        </button>
      </Group>
      <Group>
        <Row label={t("library.graphics.useDefaults")} hint={p.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
          <Switch
            checked={!p.launch.graphics_override}
            onCheckedChange={(on) => void run(setProjectGraphics(p.repo, on ? null : g))}
            aria-label={t("library.graphics.useDefaults")}
          />
        </Row>
      </Group>
      <RuntimeGroup graphics={g} onChange={set} console repo={p.installed ? p.repo : undefined} />
      {p.reshade && <ReshadeGroup project={p} openPackages={() => setPackages(true)} />}
    </div>
  )
}
