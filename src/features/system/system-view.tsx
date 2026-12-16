// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useCallback, useEffect, useState } from "react"
import { useShallow } from "zustand/react/shallow"
import { setShaderHeap } from "@/api/fix"
import { getRuntimes, openFolder, repairRuntimes } from "@/api/system"
import { Button } from "@/components/ui/button"
import { FlatGroups, Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import { PAGE_COLUMN } from "@/lib/layout"
import type { Project, RuntimeComponent, RuntimesView } from "@/lib/types"
import { cn, isChannel } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias } from "@/state/snapshot"
import { allProjects, useStore } from "@/state/store"

/** The NVIDIA shader heap larp's setup guide gives a card (launch_profile.rs, shader_heap_mb). */
function shaderHeapMb(vram: number | null): number {
  return vram !== null && vram >= 11 ? 2048 : 1024
}

/** A build's runtimes (actions.rs `runtimes`), read again when a job ends (a repair, an update) and on Verify. */
export function useRuntimes(repo: string | null) {
  const [view, setView] = useState<RuntimesView | null>(null)
  const jobRunning = useStore((s) => !!s.snap?.job.running)
  const load = useCallback(() => {
    if (!repo) return setView(null)
    void run(getRuntimes(repo)).then((found) => found && setView(found))
  }, [repo])
  useEffect(load, [load, jobRunning])
  return { view, load }
}

/**
 * System: a ROME VI build's runtimes (its package's bin\runtimes.json, client_runtimes.rs), each
 * checked against the SHA-256 the build pins, with Repair, and the optional ones to install; then
 * This PC (the NVIDIA shader heap). Same page column and flat groups as Settings; a picker when
 * more than one ROME VI build is installed (runtimes are per package).
 */
export function SystemView() {
  const t = useT()
  const alias = useAlias()
  const builds = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => isChannel(p.repo) && p.installed) : [])))
  const chosen = useStore((s) => s.systemBuild)
  const openSystem = useStore((s) => s.openSystem)
  const build = builds.find((p) => p.repo === chosen) ?? builds[0] ?? null
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(PAGE_COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("system.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("system.description")}</p>
        </div>
        {builds.length > 1 && build && (
          <Select
            label={t("system.build")}
            value={build.repo}
            options={builds.map((p) => ({ value: p.repo, label: alias(p).name }))}
            onChange={(repo) => openSystem(repo)}
          />
        )}
      </header>
      <div className={cn(PAGE_COLUMN, "space-y-10 pt-8 pb-12")}>
        {build ? <BuildRuntimes key={build.repo} project={build} /> : <p className="text-body text-fg-2">{t("system.noBuilds")}</p>}
        <FlatGroups>
          <ThisPc repo={build?.repo ?? null} />
        </FlatGroups>
      </div>
    </div>
  )
}

function BuildRuntimes({ project: p }: { project: Project }) {
  const t = useT()
  const { view, load } = useRuntimes(p.repo)
  const busy = useStore((s) => !!s.snap?.job.running)
  if (!view) return null
  if (!view.listed) return <p className="text-body text-fg-2">{t("system.notListed")}</p>
  const locked = busy || view.running
  const required = view.components.filter((c) => c.required)
  const optional = view.components.filter((c) => !c.required)
  const broken = required.some((c) => c.state !== "verified")
  const repair = (name: string | null) => void run(repairRuntimes(p.repo, name))
  const row = (c: RuntimeComponent) => <ComponentRow key={c.name} component={c} locked={locked} onRepair={() => repair(c.name)} />
  return (
    <>
      {view.running && <p className="text-body text-fg-2">{t("system.running")}</p>}
      <FlatGroups>
        <Group
          title={t("system.runtimes.title")}
          description={t("system.runtimes.hint")}
          action={
            <div className="flex gap-2">
              <Button size="sm" variant="ghost" onClick={() => void run(openFolder("runtimes", p.repo))}>
                {t("system.runtimes.open")}
              </Button>
              {broken ? (
                <Button size="sm" variant="secondary" disabled={locked} onClick={() => repair(null)}>
                  {t("system.runtimes.repairAll")}
                </Button>
              ) : (
                <Button size="sm" variant="secondary" disabled={busy} onClick={load}>
                  {t("system.runtimes.verify")}
                </Button>
              )}
            </div>
          }
        >
          {required.map(row)}
        </Group>
        {optional.length > 0 && (
          <Group title={t("system.optional.title")} description={t("system.optional.hint")}>
            {optional.map(row)}
          </Group>
        )}
      </FlatGroups>
    </>
  )
}

/** A runtime: name and version, what is wrong with it, its state with a plain dot, and Repair or Install. */
function ComponentRow({ component: c, locked, onRepair }: { component: RuntimeComponent; locked: boolean; onRepair(): void }) {
  const t = useT()
  const lines = [
    c.missing.length && c.state !== "not_installed" ? t("system.missing", { files: c.missing.join(", ") }) : null,
    c.changed.length ? t("system.changed", { files: c.changed.join(", ") }) : null,
    c.nvidia ? t("system.nvidiaOnly") : null,
  ].filter((l): l is string => !!l)
  const label = c.version ? `${c.label} ${c.version}` : c.label
  return (
    <Row
      label={label}
      hint={
        lines.length ? (
          <>
            {lines.map((line) => (
              <span key={line} className="block break-all">
                {line}
              </span>
            ))}
          </>
        ) : undefined
      }
    >
      <div className="flex items-center gap-3">
        <span className="flex items-center gap-1.5 text-secondary text-fg-3">
          <span aria-hidden className={cn("size-1.5 rounded-full", c.state === "verified" ? "bg-ok" : c.state === "needs_repair" ? "bg-warn" : "bg-fg-4")} />
          {t(`system.state.${c.state}`)}
        </span>
        {c.state !== "verified" && (
          <Button size="sm" variant="secondary" disabled={locked} onClick={onRepair}>
            {c.state === "not_installed" ? t("system.install") : t("system.repair")}
          </Button>
        )}
      </div>
    </Row>
  )
}

/** This PC: the NVIDIA shader heap, set through the build's program (Windows, NVIDIA cards). */
function ThisPc({ repo }: { repo: string | null }) {
  const t = useT()
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const nvidia = useStore((s) => s.snap?.system?.gpus.find((gpu) => gpu.vendor === "NVIDIA") ?? null)
  const specVram = useStore((s) => s.snap?.settings.spec_vram_gb ?? null)
  const busy = useStore((s) => !!s.snap && (s.snap.job.running || s.snap.active_builds > 0))
  if (!windows || !repo) return null
  return (
    <Group title={t("system.pc.title")}>
      <Row label={t("system.pc.shaderHeap")} hint={nvidia ? t("system.pc.shaderHeapHint", { mb: shaderHeapMb(specVram ?? nvidia.vram_gb ?? null) }) : t("system.pc.noNvidia")}>
        {nvidia && (
          <Button size="sm" variant="secondary" disabled={busy} onClick={() => void run(setShaderHeap(repo))}>
            {t("system.pc.shaderHeapSet")}
          </Button>
        )}
      </Row>
    </Group>
  )
}
