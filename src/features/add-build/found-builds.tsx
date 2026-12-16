// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect } from "react"
import { toast } from "sonner"
import { adoptBuilds, findBuilds } from "@/api/library"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { FoundBuild } from "@/lib/types"
import { cn } from "@/lib/utils"

/** The state of Add a build › On this PC: the folder looked through, what is in it, and the picks. */
export interface FoundState {
  folder: string | null
  scanning: boolean
  error: string | null
  found: FoundBuild[] | null
  picked: Set<string>
  /** Why a pick couldn't be taken in, by folder, after Add. */
  failed: Map<string, string>
}

export const emptyFound = (): FoundState => ({ folder: null, scanning: false, error: null, found: null, picked: new Set(), failed: new Map() })

/** Looks through `folder`; a checkout matched by its remote is picked at once, a name match (a guess) is not. */
export async function scanFolder(folder: string, set: (f: (s: FoundState) => FoundState) => void) {
  set(() => ({ ...emptyFound(), folder, scanning: true }))
  try {
    const found = await findBuilds(folder)
    const picked = new Set(found.filter((f) => !f.skip && f.how === "remote").map((f) => f.folder))
    set((s) => ({ ...s, scanning: false, found, picked }))
  } catch (error) {
    set((s) => ({ ...s, scanning: false, error: String(error) }))
  }
}

/** Takes the picks in; true when every one was. */
export async function adoptPicked(state: FoundState, set: (f: (s: FoundState) => FoundState) => void, t: ReturnType<typeof useT>): Promise<boolean> {
  const builds = (state.found ?? []).filter((f) => state.picked.has(f.folder)).map((f) => ({ folder: f.folder, repo: f.repo }))
  const done = await adoptBuilds(builds)
  const failed = new Map<string, string>()
  done.forEach((d, i) => d.error && failed.set(builds[i].folder, d.error))
  const added = done.length - failed.size
  if (added > 0) toast.success(t("dialogs.found.added", { count: added }))
  set((s) => ({ ...s, failed, picked: new Set([...s.picked].filter((f) => failed.has(f))) }))
  return failed.size === 0
}

/** The body: what it does before a folder is chosen, then the matches as flat rows to tick. */
export function FoundBuilds({ state, set }: { state: FoundState; set: (f: (s: FoundState) => FoundState) => void }) {
  const t = useT()
  if (!state.folder) return <p className="mt-5 text-body text-fg-2">{t("dialogs.found.hint")}</p>
  if (state.scanning)
    return (
      <p className="mt-5 flex items-center gap-2 text-body text-fg-2">
        <Spinner className="size-4" /> {t("dialogs.found.scanning")}
      </p>
    )
  if (state.error) return <p className="mt-5 text-secondary text-bad">{state.error}</p>
  const found = state.found ?? []
  if (found.length === 0) return <p className="mt-5 text-body text-fg-2">{t("dialogs.found.none")}</p>
  const toggle = (folder: string) =>
    set((current) => {
      const picked = new Set(current.picked)
      if (picked.has(folder)) picked.delete(folder)
      else picked.add(folder)
      return { ...current, picked }
    })
  return (
    <div className="mt-5">
      <p className="text-secondary text-fg-3">{t("dialogs.found.inPlace")}</p>
      <ul className="mt-3 max-h-[320px] divide-y divide-line overflow-y-auto border-y border-line">
        {found.map((build) => (
          <FoundRow key={build.folder} build={build} picked={state.picked.has(build.folder)} failed={state.failed.get(build.folder)} onToggle={() => toggle(build.folder)} />
        ))}
      </ul>
    </div>
  )
}

function FoundRow({ build, picked, failed, onToggle }: { build: FoundBuild; picked: boolean; failed?: string; onToggle(): void }) {
  const t = useT()
  const id = `found-${build.folder}`
  const what = build.checkout ? (build.program ? t("dialogs.found.checkoutBuilt") : t("dialogs.found.checkout")) : t("dialogs.found.program")
  const why = build.skip === "installed" ? t("dialogs.found.installed") : build.skip === "duplicate" ? t("dialogs.found.duplicate") : build.how === "name" ? t("dialogs.found.guess") : null
  return (
    <li className={cn("flex items-start gap-3 py-3", build.skip && "opacity-50")}>
      <input
        id={id}
        type="checkbox"
        disabled={!!build.skip}
        checked={picked}
        onChange={onToggle}
        className="mt-1 size-4 shrink-0 cursor-pointer accent-[var(--color-accent)] disabled:cursor-default"
      />
      <label htmlFor={id} className={cn("min-w-0 flex-1", !build.skip && "cursor-pointer")}>
        <span className="block text-body text-fg">{build.name}</span>
        <span dir="ltr" className="block truncate text-[12px] leading-[16px] text-fg-3">
          {build.folder}
        </span>
        <span className="mt-0.5 block text-[12px] leading-[16px] text-fg-3">{[what, why].filter(Boolean).join(" · ")}</span>
        {failed && <span className="mt-1 block text-secondary text-bad">{failed}</span>}
      </label>
    </li>
  )
}

/**
 * The folder that holds the launcher's own install folder, when the player chose it: that is where
 * they keep builds (D:\\Downloads for D:\\Downloads\\romevi). Null for the default folder in
 * AppData, which holds no builds.
 */
export function besideInstall(workspace: string | undefined, custom: boolean | undefined): string | null {
  if (!workspace || !custom) return null
  const trimmed = workspace.replace(/[\\/]+$/, "")
  const cut = Math.max(trimmed.lastIndexOf("\\"), trimmed.lastIndexOf("/"))
  if (cut <= 0) return null
  const parent = trimmed.slice(0, cut)
  // A drive's root keeps its separator (D:\\).
  return /^[A-Za-z]:$/.test(parent) ? `${parent}\\` : parent
}

/** Opens the scan at once when the dialog was opened on a folder (`open({ kind: "import", folder })`). */
export function useScanOnOpen(open: boolean, folder: string | undefined, set: (f: (s: FoundState) => FoundState) => void) {
  useEffect(() => {
    if (open && folder) void scanFolder(folder, set)
  }, [open, folder, set])
}
