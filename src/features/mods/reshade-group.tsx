// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useState } from "react"
import { ChevronLeft, ChevronRight } from "lucide-react"
import { checkReshade, installReshade, removeReshade, setReshadeLook, setReshadeOn, setReshadePackage } from "@/api/mods"
import { openLinkInBrowser } from "@/api/system"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import type { Project, ReshadeLook, ReshadeView } from "@/lib/types"
import { run } from "@/state/refresh"

/** The looks offered: Ignition's presets (src-tauri/src/reshade.rs, LOOKS). */
const LOOKS: ReshadeLook[] = ["none", "sharp", "vivid", "cinematic", "own"]

/**
 * ReShade on a larp build's Graphics tab (src-tauri/src/reshade.rs): offered, never there by
 * itself. Install, on or off, the look, the effect packages behind a drill-in, Remove.
 */
export function ReshadeGroup({ project, openPackages }: { project: Project; openPackages(): void }) {
  const t = useT()
  const reshade = project.reshade
  const [confirming, setConfirming] = useState(false)
  const checked = reshade?.checked ?? true
  useEffect(() => {
    if (!checked) void run(checkReshade())
  }, [checked])
  if (!reshade) return null
  const working = !!reshade.busy || reshade.waiting
  const install = () => void run(installReshade(project.repo))
  const update = reshade.update
  const lookLabel = (look: ReshadeLook) => t(`library.graphics.reshade.looks.${look}`)
  const status = reshade.busy ? (
    <p className="flex items-center gap-2 px-1 text-secondary text-fg-3">
      <Spinner className="size-3.5" />
      {reshade.busy}
    </p>
  ) : reshade.waiting ? (
    <p className="px-1 text-secondary text-fg-3">{t("library.graphics.reshade.waiting")}</p>
  ) : reshade.error ? (
    <p className="px-1 text-secondary text-bad">{reshade.error}</p>
  ) : null

  return (
    <div className="space-y-2">
      <Group title={t("library.graphics.reshade.title")} description={t("library.graphics.reshade.description")}>
        {!reshade.installed && reshade.foreign && <Row label={t("library.graphics.reshade.foreign")} hint={t("library.graphics.reshade.foreignHint")} />}
        {!reshade.installed && !reshade.foreign && (
          <Row
            label={t("library.graphics.reshade.install")}
            hint={reshade.latest ? t("library.graphics.reshade.installHintVersion", { version: reshade.latest }) : t("library.graphics.reshade.installHint")}
          >
            <Button size="sm" disabled={working} onClick={install}>
              {t("library.graphics.reshade.installButton")}
            </Button>
          </Row>
        )}
        {reshade.installed && (
          <>
            <Row
              label={t("library.graphics.reshade.title")}
              hint={
                reshade.missing
                  ? t("library.graphics.reshade.missing")
                  : reshade.on
                    ? t("library.graphics.reshade.onHint", { version: reshade.version ?? "" })
                    : t("library.graphics.reshade.offHint", { version: reshade.version ?? "" })
              }
            >
              <Switch
                checked={reshade.on}
                disabled={working || reshade.missing}
                onCheckedChange={(on) => void run(setReshadeOn(project.repo, on))}
                aria-label={t("library.graphics.reshade.title")}
              />
            </Row>
            <Row
              label={t("library.graphics.reshade.update")}
              hint={
                update
                  ? t("library.graphics.reshade.updateNewer", { version: reshade.latest ?? "" })
                  : reshade.latest
                    ? t("library.graphics.reshade.updateCurrent")
                    : reshade.checked
                      ? t("library.graphics.reshade.updateUnknown")
                      : t("library.graphics.reshade.updateChecking")
              }
            >
              {update ? (
                <Button size="sm" disabled={working} onClick={install}>
                  {t("library.graphics.reshade.updateButton", { version: reshade.latest ?? "" })}
                </Button>
              ) : (
                <Button size="sm" variant="ghost" disabled={!reshade.checked} onClick={() => void run(checkReshade(true))}>
                  {t("library.graphics.reshade.checkAgain")}
                </Button>
              )}
            </Row>
            <Row label={t("library.graphics.reshade.look")} hint={`${t(`library.graphics.reshade.lookHints.${reshade.look}`)} ${t("library.graphics.reshade.lookCredit")}`}>
              <Select
                label={t("library.graphics.reshade.look")}
                value={reshade.look}
                options={LOOKS.map((look) => ({ value: look, label: lookLabel(look) }))}
                onChange={(look) => void run(setReshadeLook(project.repo, look as ReshadeLook))}
              />
            </Row>
            <button type="button" onClick={openPackages} className="group block w-full cursor-pointer text-start">
              <Row label={t("library.graphics.reshade.packages")} hint={t("library.graphics.reshade.packagesHint", { count: reshade.packages.length })}>
                <ChevronRight className="size-4 text-fg-4 group-hover:text-fg" aria-hidden />
              </Row>
            </button>
            <Row label={t("library.graphics.reshade.remove")} hint={t("library.graphics.reshade.removeHint")}>
              {confirming ? (
                <>
                  <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
                    {t("common.cancel")}
                  </Button>
                  <Button
                    size="sm"
                    variant="danger"
                    disabled={working}
                    onClick={() => {
                      setConfirming(false)
                      void run(removeReshade(project.repo))
                    }}
                  >
                    {t("library.graphics.reshade.removeButton")}
                  </Button>
                </>
              ) : (
                <Button size="sm" variant="ghost" disabled={working} onClick={() => setConfirming(true)}>
                  {t("library.graphics.reshade.removeButton")}
                </Button>
              )}
            </Row>
          </>
        )}
      </Group>
      {status}
    </div>
  )
}

/** The drill-in: ReShade's own list of effect packages, the ones its setup ticks first. */
export function ReshadePackages({ project, back }: { project: Project; back(): void }) {
  const t = useT()
  const [all, setAll] = useState(false)
  const reshade: ReshadeView | null = project.reshade
  if (!reshade) return null
  const working = !!reshade.busy || reshade.waiting
  const shown = all ? reshade.package_list : reshade.package_list.filter((x) => x.recommended || x.installed)
  return (
    <div className="space-y-4">
      <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
        <ChevronLeft className="size-4" /> {t("common.back")}
      </button>
      <Group title={t("library.graphics.reshade.packages")} description={t("library.graphics.reshade.packagesDescription")}>
        {reshade.package_list.length === 0 && (
          <Row label={reshade.checked ? t("library.graphics.reshade.packagesNone") : t("library.graphics.reshade.updateChecking")} />
        )}
        {shown.map((reshadePackage) => (
          <Row
            key={reshadePackage.name}
            label={reshadePackage.name}
            hint={
              <>
                {reshadePackage.description}
                {reshadePackage.repository && (
                  <>
                    {" "}
                    <button type="button" className="cursor-pointer text-accent-fg hover:underline" onClick={() => void run(openLinkInBrowser(reshadePackage.repository!))}>
                      {t("library.graphics.reshade.source")}
                    </button>
                  </>
                )}
              </>
            }
          >
            <Switch
              checked={reshadePackage.installed}
              disabled={working || !reshade.installed}
              onCheckedChange={(on) => void run(setReshadePackage(project.repo, reshadePackage.name, on))}
              aria-label={reshadePackage.name}
            />
          </Row>
        ))}
      </Group>
      {!all && reshade.package_list.length > shown.length && (
        <Button size="sm" variant="ghost" onClick={() => setAll(true)}>
          {t("library.graphics.reshade.showAll", { count: reshade.package_list.length })}
        </Button>
      )}
      {reshade.busy && (
        <p className="flex items-center gap-2 px-1 text-secondary text-fg-3">
          <Spinner className="size-3.5" />
          {reshade.busy}
        </p>
      )}
      {!reshade.busy && reshade.error && <p className="px-1 text-secondary text-bad">{reshade.error}</p>}
    </div>
  )
}
