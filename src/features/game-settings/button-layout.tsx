// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from "react"
import { Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { useT } from "@/i18n"
import type { RuntimeOption } from "@/lib/types"
import { Folded } from "./folded"
import { type Layout, LAYOUTS, layoutOf, namedValue } from "./option-names"

/** The button a remap option is about, by the end of its key, as the file writes its values. */
const OWN_BUTTON: Record<string, string> = {
  cross: "cross / A",
  circle: "circle / B",
  square: "square / X",
  triangle: "triangle / Y",
  l1: "L1 / LB",
  r1: "R1 / RB",
  l2: "L2 / LT",
  r2: "R2 / RT",
  l3: "L3 / LS",
  r3: "R3 / RS",
  up: "d-pad up",
  down: "d-pad down",
  left: "d-pad left",
  right: "d-pad right",
  options: "options / Menu",
  touchpad_click: "touchpad click / View",
}

const ownButton = (key: string) => Object.entries(OWN_BUTTON).find(([end]) => key.endsWith(`_${end}`))?.[1] ?? null

/**
 * What each button of a controller presses while playing (the file's controller_remap options),
 * one set at a time: on foot, and in each kind of vehicle. Folded away, as few change it.
 */
export function ButtonLayout({ options, control }: { options: RuntimeOption[]; control(option: RuntimeOption, label: string): React.ReactNode }) {
  const t = useT()
  const [chosen, setChosen] = useState<Layout>("foot")
  const layouts = LAYOUTS.filter((layout) => options.some((option) => layoutOf(option.key) === layout))
  if (!layouts.length) return null
  const layout = layouts.includes(chosen) ? chosen : layouts[0]
  return (
    <Folded show={t("runtimeOptions.layout.show")} hide={t("runtimeOptions.layout.hide")} hint={t("runtimeOptions.layout.hint")}>
      <Row label={t("runtimeOptions.layout.where")}>
        <Segmented<Layout>
          label={t("runtimeOptions.layout.where")}
          size="sm"
          value={layout}
          options={layouts.map((value) => ({ value, label: t(`runtimeOptions.layout.${value}`) }))}
          onChange={setChosen}
        />
      </Row>
      {options
        .filter((option) => layoutOf(option.key) === layout)
        .map((option) => {
          const own = ownButton(option.key)
          const label = own ? (namedValue(t, option.key, own) ?? own) : (option.name ?? option.key)
          return (
            <Row key={option.key} label={label}>
              {control(option, label)}
            </Row>
          )
        })}
    </Folded>
  )
}
