// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { pickFile } from "@/api/dialogs"
import { setDefaultGraphics } from "@/api/launch"
import { downloadNvidiaFiles, setFsrDll } from "@/api/settings"
import { MetalfxRows } from "@/features/settings/mac-runner"
import { GraphicsGroups, RuntimeGroup } from "@/features/shared/graphics-groups"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { run } from "@/state/refresh"
import { useProjects, useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { useT } from "@/i18n"

/** Settings › Graphics: the default graphics, the runtime and upscaling. */
export function GraphicsSection() {
  const t = useT()
  const settings = useSettings()
  const projects = useProjects()
  const mac = useStore((x) => x.snap!.brand.platform === "macos")
  return (
    <>
      <GraphicsGroups graphics={settings.graphics} onChange={(graphics) => void run(setDefaultGraphics(graphics))} />
      {projects.some((p) => p.launch_profile) && (
        <RuntimeGroup graphics={settings.graphics} onChange={(graphics) => void run(setDefaultGraphics(graphics))} />
      )}
      <Group
        title={mac ? t("settings.upscalingMac.title") : t("settings.upscaling.title")}
        description={mac ? t("settings.upscalingMac.description") : t("settings.upscaling.description")}
      >
        {mac ? (
          <MetalfxRows runner={settings.mac_runner} />
        ) : (
          <Row
            label={t("settings.nvidia.title")}
            hint={settings.nvidia.busy ? settings.nvidia.status ?? "" : settings.nvidia.status ?? (settings.nvidia.ready ? t("settings.nvidia.ready") : t("settings.nvidia.missing"))}
          >
            <Button size="sm" variant="primary" disabled={settings.nvidia.busy} onClick={() => void run(downloadNvidiaFiles())}>
              {t("settings.nvidia.get")}
            </Button>
          </Row>
        )}
        <Row label={t("settings.fsr.title")} hint={settings.fsr_dll ? (settings.fsr_ok ? settings.fsr_dll : t("settings.fsr.gone")) : t("settings.fsr.none")}>
          <div className="flex gap-2">
            <Button
              size="sm"
              onClick={async () => {
                const path = await pickFile(t("settings.fsr.pickTitle"), [{ name: t("settings.fsr.filter"), extensions: ["dll"] }])
                if (path) void run(setFsrDll(path))
              }}
            >
              {t("settings.fsr.choose")}
            </Button>
            {settings.fsr_dll && (
              <Button size="sm" variant="ghost" onClick={() => void run(setFsrDll(null))}>
                {t("settings.fsr.clear")}
              </Button>
            )}
          </div>
        </Row>
      </Group>
    </>
  )
}
