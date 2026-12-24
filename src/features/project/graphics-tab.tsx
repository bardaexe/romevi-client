// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setProjectGraphics, setProjectKeepGameSettings } from "@/api/launch"
import { Group, Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { ChevronRight } from "lucide-react"
import { useState } from "react"
import { RuntimeGameSettings } from "@/features/game-settings/runtime-game-settings"
import { ReshadeGroup, ReshadePackages } from "@/features/mods/reshade-group"
import { GraphicsGroups, RuntimeGroup } from "@/features/shared/graphics-groups"
import { useT } from "@/i18n"
import type { Graphics, Project } from "@/lib/types"
import { isChannel } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

export function GraphicsTab({ project }: { project: Project }) {
  const t = useT()
  if (project.standalone && !project.launch_profile) {
    return <p className="text-body text-fg-3">{t("library.graphics.standalone")}</p>
  }
  const saved = project.launch.graphics
  const set = (graphics: Graphics) => void run(setProjectGraphics(project.repo, graphics))
  // A build with its own launch profile (larp) takes only the console and its own options.
  if (project.launch_profile) return <ProfileGraphics project={project} />
  return (
    <div className="space-y-8">
      <Group>
        <Row label={t("library.graphics.useDefaults")} hint={project.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
          <Switch
            checked={!project.launch.graphics_override}
            onCheckedChange={(on) => void run(setProjectGraphics(project.repo, on ? null : saved))}
            aria-label={t("library.graphics.useDefaults")}
          />
        </Row>
        <Row label={t("library.graphics.keepGame")} hint={t("library.graphics.keepGameHint")}>
          <Switch
            checked={project.launch.keep_game_settings}
            onCheckedChange={(value) => void run(setProjectKeepGameSettings(project.repo, value))}
            aria-label={t("library.graphics.keepGame")}
          />
        </Row>
      </Group>
      <GraphicsGroups graphics={saved} onChange={set} />
    </div>
  )
}

/** A build with a launch profile (larp): the console, the profile's options, and ReShade on Windows. */
function ProfileGraphics({ project }: { project: Project }) {
  const t = useT()
  const [packages, setPackages] = useState(false)
  const [gameSettings, setGameSettings] = useState(false)
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  const saved = project.launch.graphics
  const set = (graphics: Graphics) => void run(setProjectGraphics(project.repo, graphics))
  if (packages && project.reshade) return <ReshadePackages project={project} back={() => setPackages(false)} />
  // A ROME VI build: this tab is its Game settings, in sub-sections. The launch profile's own
  // options (larp's start) do not reach its launch.ps1: Developer mode only.
  if (isChannel(project.repo)) {
    return (
      <RuntimeGameSettings
        project={project}
        effects={project.reshade && <ReshadeGroup project={project} openPackages={() => setPackages(true)} />}
        advanced={
          developer && (
            <>
              <Group>
                <Row label={t("library.graphics.useDefaults")} hint={project.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
                  <Switch
                    checked={!project.launch.graphics_override}
                    onCheckedChange={(on) => void run(setProjectGraphics(project.repo, on ? null : saved))}
                    aria-label={t("library.graphics.useDefaults")}
                  />
                </Row>
              </Group>
              <RuntimeGroup graphics={saved} onChange={set} repo={project.installed ? project.repo : undefined} />
            </>
          )
        }
      />
    )
  }
  if (gameSettings) return <RuntimeGameSettings project={project} back={() => setGameSettings(false)} />
  return (
    <div className="space-y-8">
      <Group>
        <button type="button" onClick={() => setGameSettings(true)} className="group block w-full cursor-pointer text-start">
          <Row label={t("runtime.row")} hint={t("runtime.rowHint")}>
            <ChevronRight className="size-4 text-fg-4 group-hover:text-fg rtl:rotate-180" aria-hidden />
          </Row>
        </button>
      </Group>
      <Group>
        <Row label={t("library.graphics.useDefaults")} hint={project.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
          <Switch
            checked={!project.launch.graphics_override}
            onCheckedChange={(on) => void run(setProjectGraphics(project.repo, on ? null : saved))}
            aria-label={t("library.graphics.useDefaults")}
          />
        </Row>
      </Group>
      <RuntimeGroup graphics={saved} onChange={set} console repo={project.installed ? project.repo : undefined} />
      {project.reshade && <ReshadeGroup project={project} openPackages={() => setPackages(true)} />}
    </div>
  )
}
