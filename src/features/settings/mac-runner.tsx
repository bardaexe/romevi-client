// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { FolderOpen } from "lucide-react"
import { pickFile, pickFolder } from "@/api/dialogs"
import { setMacRunner } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Row, Group } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import type { MacRunner, MacRunnerChoice, RunnerKind } from "@/lib/types"
import { run } from "@/state/refresh"

/** Saves the runner settings with one change. */
function save(runner: MacRunner, patch: Partial<MacRunnerChoice>) {
  const { kind, bottle, wine, prefix, metalfx, streamline_dir, proton } = { ...runner, ...patch }
  void run(setMacRunner({ kind, bottle, wine, prefix, metalfx, streamline_dir, proton }))
}

/** The path as the hint shows it, or "Not set". */
function shown(path: string, unset: string) {
  return path.trim() ? path : unset
}

/** Which runner starts the Windows builds on a Mac (runner.rs): CrossOver's bottle or a Wine prefix. */
export function MacRunnerGroup({ runner }: { runner: MacRunner }) {
  const t = useT()
  const kinds: { value: RunnerKind; label: string }[] = [
    { value: "none", label: t("settings.macRunner.none") },
    { value: "crossover", label: t("settings.macRunner.crossover") },
    { value: "wine", label: t("settings.macRunner.wine") },
  ]
  const status =
    runner.kind === "none" ? t("settings.macRunner.noneHint") : runner.problem ?? t("settings.macRunner.ready")
  return (
    <Group title={t("settings.macRunner.title")} description={t("settings.macRunner.description")}>
      <Row stacked label={t("settings.macRunner.runner")} hint={status}>
        <Segmented
          label={t("settings.macRunner.runner")}
          size="sm"
          value={runner.kind}
          options={kinds}
          onChange={(kind) => save(runner, { kind, wine: kind === "wine" && !runner.wine && runner.found_wine ? runner.found_wine : runner.wine })}
        />
      </Row>
      {runner.kind === "crossover" && (
        <Row
          label={t("settings.macRunner.bottle")}
          hint={!runner.crossover ? t("settings.macRunner.crossoverMissing") : runner.bottles.length ? t("settings.macRunner.bottleHint") : t("settings.macRunner.noBottles")}
        >
          {runner.bottles.length > 0 && (
            <Select
              label={t("settings.macRunner.bottle")}
              value={runner.bottle}
              placeholder={t("settings.macRunner.pickBottle")}
              options={runner.bottles.map((name) => ({ value: name, label: name }))}
              onChange={(bottle) => save(runner, { bottle })}
            />
          )}
        </Row>
      )}
      {runner.kind === "wine" && (
        <>
          <Row label={t("settings.macRunner.wineProgram")} hint={runner.wine ? runner.wine : t("settings.macRunner.wineProgramHint")}>
            {!runner.wine && runner.found_wine && (
              <Button size="sm" variant="ghost" onClick={() => save(runner, { wine: runner.found_wine ?? "" })}>
                {t("settings.macRunner.useFound")}
              </Button>
            )}
            <Button
              size="sm"
              onClick={async () => {
                const wine = await pickFile(t("settings.macRunner.pickWine"), [])
                if (wine) save(runner, { wine })
              }}
            >
              {t("settings.fsr.choose")}
            </Button>
          </Row>
          <Row label={t("settings.macRunner.prefix")} hint={shown(runner.prefix, t("settings.macRunner.prefixHint"))}>
            <Button
              size="sm"
              onClick={async () => {
                const prefix = await pickFolder(t("settings.macRunner.pickPrefix"))
                if (prefix) save(runner, { prefix })
              }}
            >
              <FolderOpen /> {t("settings.fsr.choose")}
            </Button>
          </Row>
        </>
      )}
    </Group>
  )
}

/** Which Proton (or Wine) starts the Windows builds on Linux (runner.rs, proton.rs). The newest
 *  GE-Proton found is used until the player picks another. */
export function LinuxRunnerGroup({ runner }: { runner: MacRunner }) {
  const t = useT()
  const options = [
    ...runner.protons.map((p) => ({ value: p.path, label: p.name })),
    ...(runner.found_wine ? [{ value: "wine", label: runner.found_wine }] : []),
  ]
  const value =
    runner.kind === "wine" ? "wine" : runner.kind === "proton" && runner.proton ? runner.proton : (runner.protons[0]?.path ?? (runner.found_wine ? "wine" : ""))
  const hint = runner.problem ?? (value === "wine" ? t("settings.linuxRunner.wineHint") : t("settings.linuxRunner.ready"))
  return (
    <Group title={t("settings.linuxRunner.title")} description={t("settings.linuxRunner.description")}>
      <Row label={t("settings.linuxRunner.runWith")} hint={hint}>
        {options.length > 0 && (
          <Select
            label={t("settings.linuxRunner.runWith")}
            value={value}
            options={options}
            onChange={(v) => save(runner, v === "wine" ? { kind: "wine", wine: runner.found_wine ?? runner.wine } : { kind: "proton", proton: v })}
          />
        )}
      </Row>
    </Group>
  )
}

/** DLSS through MetalFX on a Mac: the switch, and the player's own Streamline folder it needs. */
export function MetalfxRows({ runner }: { runner: MacRunner }) {
  const t = useT()
  const usable = runner.kind !== "none" && !runner.problem
  return (
    <>
      <Row label={t("settings.metalfx.title")} hint={usable ? t("settings.metalfx.hint") : t("settings.metalfx.needsRunner")}>
        <Switch checked={runner.metalfx} disabled={!usable} onCheckedChange={(metalfx) => save(runner, { metalfx })} aria-label={t("settings.metalfx.title")} />
      </Row>
      {runner.metalfx && (
        <Row
          label={t("settings.metalfx.streamline")}
          hint={
            !runner.streamline_dir
              ? t("settings.metalfx.streamlineHint")
              : runner.streamline_ok
                ? t("settings.metalfx.streamlineOk", { path: runner.streamline_dir })
                : t("settings.metalfx.streamlineMissing", { path: runner.streamline_dir })
          }
        >
          <Button
            size="sm"
            onClick={async () => {
              const streamline_dir = await pickFolder(t("settings.metalfx.pickStreamline"))
              if (streamline_dir) save(runner, { streamline_dir })
            }}
          >
            <FolderOpen /> {t("settings.fsr.choose")}
          </Button>
        </Row>
      )}
    </>
  )
}
