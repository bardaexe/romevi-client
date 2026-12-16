// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useMemo, useState } from "react"
import { getSwitchGuide } from "@/api/launch"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import type { GuideSwitch, Project, SwitchGuide } from "@/lib/types"
import { run } from "@/state/refresh"
import { lineFor, switchNames, withLine } from "./switch-lines"

const DEBUG = "debug only"
/** How many typed switches are explained before "Show N more". */
const FOLDED = 3

/**
 * The build's own list of switches (switch_guide.rs; KLBF Lab's docs/klbf/launch-options.json):
 * what each typed switch does, the small-card switches for this PC, and a list to add from.
 * Nothing when the build has no list.
 */
export function SwitchGuideRows({ project, text, onChange }: { project: Project; text: string; onChange: (text: string) => void }) {
  const t = useT()
  const [guide, setGuide] = useState<SwitchGuide | null>(null)
  const [browsing, setBrowsing] = useState(false)
  const [allTyped, setAllTyped] = useState(false)
  useEffect(() => {
    void run(getSwitchGuide(project.repo)).then((g) => setGuide(g ?? null))
  }, [project.repo, project.installed, project.built])
  const byName = useMemo(() => new Map((guide?.switches ?? []).map((s) => [s.name, s])), [guide])
  if (!guide) return null

  const typed = [...new Set(switchNames(text))]
  const suggested = guide.suggested.filter((s) => !typed.includes(s.name))
  const add = (line: string) => onChange(withLine(text, line))
  const risk = (risk: string) => (risk === "safe" ? t("library.switchGuide.riskSafe") : risk === "experimental" ? t("library.switchGuide.riskExperimental") : risk === DEBUG ? t("library.switchGuide.riskDebug") : null)

  return (
    <>
      {(allTyped ? typed : typed.slice(0, FOLDED)).map((name) => {
        const known = byName.get(name)
        return (
          <Row
            key={name}
            label={<span className="font-mono" dir="ltr">{name}</span>}
            hint={
              known ? (
                <>
                  <span className="block">{known.summary}</span>
                  {risk(known.risk) && <span className="mt-1 block text-fg-3">{risk(known.risk)}</span>}
                </>
              ) : (
                t("library.switchGuide.unknown")
              )
            }
          />
        )
      })}
      {!allTyped && typed.length > FOLDED && (
        <Row label={t("library.switchGuide.showMore", { count: typed.length - FOLDED })}>
          <Button size="sm" variant="ghost" onClick={() => setAllTyped(true)}>{t("library.switchGuide.show")}</Button>
        </Row>
      )}
      {suggested.map((sug) => (
        <Row
          key={sug.name}
          label={t("library.switchGuide.suggested", { name: sug.name })}
          hint={
            <>
              <span className="block">{byName.get(sug.name)?.summary}</span>
              <span className="mt-1 block text-fg-3">{t("library.switchGuide.suggestedWhy")}</span>
            </>
          }
        >
          <Button size="sm" variant="secondary" onClick={() => add(`${sug.name}=${sug.value}`)}>{t("library.switchGuide.add")}</Button>
        </Row>
      ))}
      <Row label={t("library.switchGuide.browse")} hint={t("library.switchGuide.browseHint", { count: guide.switches.length })}>
        <Button size="sm" variant="secondary" onClick={() => setBrowsing(true)}>{t("library.switchGuide.browseButton")}</Button>
      </Row>
      <BrowseDialog open={browsing} onClose={() => setBrowsing(false)} switches={guide.switches} typed={typed} onAdd={(s) => add(lineFor(s))} risk={risk} />
    </>
  )
}

function BrowseDialog({
  open,
  onClose,
  switches,
  typed,
  onAdd,
  risk,
}: {
  open: boolean
  onClose: () => void
  switches: GuideSwitch[]
  typed: string[]
  onAdd: (s: GuideSwitch) => void
  risk: (r: string) => string | null
}) {
  const t = useT()
  const [query, setQuery] = useState("")
  const [category, setCategory] = useState("__all")
  const [showDebug, setShowDebug] = useState(false)
  const [opened, setOpened] = useState<string | null>(null)
  const categories = useMemo(() => [...new Set(switches.map((s) => s.category).filter(Boolean))].sort(), [switches])
  const needle = query.trim().toLowerCase()
  const matching = switches.filter(
    (s) => (category === "__all" || s.category === category) && (!needle || s.name.toLowerCase().includes(needle) || s.summary.toLowerCase().includes(needle)),
  )
  const debugCount = matching.filter((s) => s.risk === DEBUG).length
  const shown = showDebug ? matching : matching.filter((s) => s.risk !== DEBUG)

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title={t("library.switchGuide.dialogTitle")}
      description={t("library.switchGuide.dialogDescription")}
      className="w-[min(720px,calc(100vw-48px))]"
      footer={<Button variant="ghost" onClick={onClose}>{t("common.close")}</Button>}
    >
      <div className="flex gap-2">
        <Input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("library.switchGuide.search")} aria-label={t("library.switchGuide.search")} className="flex-1" />
        <Select
          label={t("library.switchGuide.category")}
          value={category}
          onChange={setCategory}
          options={[{ value: "__all", label: t("library.switchGuide.allCategories") }, ...categories.map((c) => ({ value: c, label: c }))]}
        />
      </div>
      <div className="mt-3 divide-y divide-line">
        {shown.map((guideSwitch) => {
          const added = typed.includes(guideSwitch.name)
          return (
            <div key={guideSwitch.name} className="flex items-start gap-3 py-3">
              <button type="button" className="min-w-0 flex-1 cursor-pointer text-start" onClick={() => setOpened(opened === guideSwitch.name ? null : guideSwitch.name)} aria-expanded={opened === guideSwitch.name}>
                <span className="block font-mono text-secondary text-fg" dir="ltr">{guideSwitch.name}</span>
                <span className="mt-0.5 block text-secondary text-fg-2">{guideSwitch.summary}</span>
                <span className="mt-0.5 block text-caption text-fg-3">
                  {[risk(guideSwitch.risk), guideSwitch.values && t("library.switchGuide.values", { values: guideSwitch.values }), guideSwitch.default && t("library.switchGuide.default", { value: guideSwitch.default })].filter(Boolean).join(" · ")}
                </span>
                {opened === guideSwitch.name && guideSwitch.expect && <span className="mt-2 block text-caption text-fg-2">{guideSwitch.expect}</span>}
              </button>
              <Button size="sm" variant="ghost" disabled={added} onClick={() => onAdd(guideSwitch)}>
                {added ? t("library.switchGuide.added") : t("library.switchGuide.add")}
              </Button>
            </div>
          )
        })}
        {shown.length === 0 && <p className="py-6 text-center text-secondary text-fg-3">{t("library.switchGuide.none")}</p>}
      </div>
      {!showDebug && debugCount > 0 && (
        <Button size="sm" variant="ghost" className="mt-2" onClick={() => setShowDebug(true)}>
          {t("library.switchGuide.showDebug", { count: debugCount })}
        </Button>
      )}
    </Dialog>
  )
}
