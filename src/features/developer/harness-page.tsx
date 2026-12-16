// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useMemo, useState } from "react"
import { ExternalLink, FolderOpen } from "lucide-react"
import { getHarnessResults, getHarnessScenarios, openHarnessResult, runHarness, setHarness } from "@/api/developer"
import { openFolder } from "@/api/system"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { sessionWhen } from "@/features/bench/format"
import { t as translate, useT } from "@/i18n"
import type { HarnessResult, HarnessScenarios, HarnessSummary } from "@/lib/types"
import { run } from "@/state/refresh"
import { useDeveloper, useProjects } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { SwitchRow } from "./dev-pages"

/** How many of the latest harness results the page lists. */
const RESULTS_SHOWN = 5

/** The Test harness row's line: off, on with no runs, or the newest verdict. */
export function harnessStatus(on: boolean, last: HarnessSummary | null): string {
  if (!on) return translate("settings.developer.harness.off")
  if (!last) return translate("settings.developer.harness.none")
  return translate("settings.developer.harness.last", { result: resultWord(last.result), scenario: last.scenario, when: sessionWhen(last.finished_at) })
}

const RESULT_WORDS = { pass: "settings.developer.harness.pass", fail: "settings.developer.harness.fail", error: "settings.developer.harness.error" } as const
const resultWord = (result: HarnessResult) => translate(RESULT_WORDS[result])
const RESULT_TONE: Record<HarnessResult, string> = { pass: "text-ok", fail: "text-bad", error: "text-warn" }
const BUILTIN_SCENARIOS = {
  boot: "settings.developer.harness.scenarios.boot",
  smoke: "settings.developer.harness.scenarios.smoke",
  soak: "settings.developer.harness.scenarios.soak",
} as const

/**
 * Settings › Developer › Test harness (src-tauri/src/harness.rs): only its switch until it is
 * on; then an installed project, a scenario and Run, and that project's last verdicts, each
 * opening its JSON. Agents run the same with `harness` (CLI, agent tool, MCP).
 */
export function HarnessPage() {
  const t = useT()
  const dev = useDeveloper()
  const projects = useProjects()
  const on = dev.harness_on
  const busy = useStore((x) => x.snap!.job.running)
  const newest = dev.harness_last?.file
  const installed = useMemo(() => projects.filter((p) => p.installed && p.runnable), [projects])
  const [chosen, setChosen] = useState("")
  const repo = installed.some((p) => p.repo === chosen) ? chosen : (installed[0]?.repo ?? "")
  const [found, setFound] = useState<HarnessScenarios | null>(null)
  const [picked, setPicked] = useState("boot")
  const [verdicts, setVerdicts] = useState<HarnessSummary[]>([])
  useEffect(() => {
    if (!on || !repo) return
    let live = true
    void run(getHarnessScenarios(repo)).then((x) => live && x && setFound(x))
    return () => {
      live = false
    }
  }, [on, repo])
  // Again after each run: the newest verdict's file changes.
  useEffect(() => {
    if (!on || !repo) return
    let live = true
    void run(getHarnessResults(repo, RESULTS_SHOWN)).then((x) => live && x && setVerdicts(x))
    return () => {
      live = false
    }
  }, [on, repo, newest])
  const scenarios = found?.scenarios ?? []
  const scenario = scenarios.find((x) => x.name === picked) ?? scenarios[0]
  const describe = (name: string, source: string, own: string) =>
    source === "builtin" && name in BUILTIN_SCENARIOS ? t(BUILTIN_SCENARIOS[name as keyof typeof BUILTIN_SCENARIOS]) : own
  return (
    <>
      <Group title={t("settings.developer.harness.title")} description={t("settings.developer.harness.description")}>
        <SwitchRow label={t("settings.developer.harness.on")} hint={t("settings.developer.harness.onHint")} checked={on} set={(v) => void run(setHarness(v))} />
        {on && installed.length === 0 && <Row label={t("settings.developer.harness.noProjects")} />}
        {on && installed.length > 0 && (
          <>
            <Row label={t("settings.developer.harness.project")} hint={t("settings.developer.harness.projectHint")}>
              <Select value={repo} options={installed.map((p) => ({ value: p.repo, label: p.name }))} onChange={setChosen} label={t("settings.developer.harness.project")} />
            </Row>
            <Row
              label={t("settings.developer.harness.scenario")}
              hint={busy ? t("settings.developer.harness.busy") : scenario ? describe(scenario.name, scenario.source, scenario.description) : undefined}
            >
              {scenario && (
                <Select value={scenario.name} options={scenarios.map((x) => ({ value: x.name, label: x.name }))} onChange={setPicked} label={t("settings.developer.harness.scenario")} className="min-w-32" />
              )}
              <Button size="sm" disabled={busy || !scenario} onClick={() => scenario && void run(runHarness(repo, scenario.name))}>
                {busy && <Spinner />} {t("settings.developer.harness.run")}
              </Button>
            </Row>
            {found?.problems.map((problem) => <Row key={problem} label={t("settings.developer.harness.skipped", { problem })} />)}
          </>
        )}
      </Group>
      {on && repo && (
        <Group title={t("settings.developer.harness.results")}>
          {verdicts.length === 0 && <Row label={t("settings.developer.harness.noResults")} />}
          {verdicts.map((verdict) => (
            <button key={verdict.file} type="button" onClick={() => void run(openHarnessResult(verdict.file))} className="group block w-full cursor-pointer text-start">
              <Row
                label={<span className={RESULT_TONE[verdict.result]}>{resultWord(verdict.result)}</span>}
                hint={[t("settings.developer.harness.row", { scenario: verdict.scenario, when: sessionWhen(verdict.finished_at) }), verdict.reasons[0]].filter(Boolean).join(". ")}
              >
                <ExternalLink className="size-4 text-fg-4 group-hover:text-fg" aria-hidden />
              </Row>
            </button>
          ))}
          <Row label={t("settings.developer.harness.folder")} hint={t("settings.developer.harness.folderHint")}>
            <Button size="sm" variant="ghost" onClick={() => void run(openFolder("harness"))} aria-label={t("common.openFolder")}>
              <FolderOpen />
            </Button>
          </Row>
        </Group>
      )}
    </>
  )
}
