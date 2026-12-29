// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { openLink } from "@/api/links"
import type { JoinPrompt, ServerMod } from "@/api/types/permissions"
import { formatBytes, useT } from "@/i18n"

/** What the sources call themselves; a mod the server's owner put there has none. */
const SOURCES: Partial<Record<string, string>> = { github: "GitHub", gitlab: "GitLab", codeberg: "Codeberg", vipermods: "ViperMods", vicemods: "Vice Mods" } // i18n-ignore: names of sites

export const hasPrograms = (prompt: JoinPrompt): boolean => prompt.mods?.list.some((mod) => mod.program) ?? false

/** The mods of the server, all of them: there is no choosing. Programs come first, under their warning. */
export function ModsBlock({ mods }: { mods: NonNullable<JoinPrompt["mods"]> }) {
  const t = useT()
  const programs = mods.list.filter((mod) => mod.program)
  const files = mods.list.filter((mod) => !mod.program)
  const tooBig = mods.free_bytes !== null && mods.free_bytes < mods.download_bytes
  return (
    <section data-row tabIndex={-1} aria-label={t("servers.mods.name", { count: mods.list.length })} className="py-4 outline-none first:pt-0">
      <h4 className="text-body font-semibold text-fg">{t("servers.mods.name", { count: mods.list.length })}</h4>
      <p className="mt-0.5 text-secondary text-fg-2">{t("servers.mods.together")}</p>
      {programs.length > 0 && (
        <div className="mt-3 rounded-lg border border-warn/40 p-3">
          <h5 className="text-secondary font-semibold text-warn">{t("servers.mods.programs")}</h5>
          <p className="mt-0.5 text-secondary text-warn">{t("servers.mods.programsWarn")}</p>
          <ModList mods={programs} />
        </div>
      )}
      {files.length > 0 && (
        <div className="mt-3">
          <h5 className="text-secondary font-semibold text-fg">{t("servers.mods.files")}</h5>
          <p className="mt-0.5 text-secondary text-fg-2">{t("servers.mods.filesMeans")}</p>
          <ModList mods={files} />
        </div>
      )}
      <p className="mt-3 text-secondary text-fg-2 tabular-nums">
        {t("servers.mods.download", { size: formatBytes(mods.download_bytes) })}
        {mods.free_bytes !== null && <> · {t("servers.mods.free", { size: formatBytes(mods.free_bytes) })}</>}
      </p>
      {tooBig && <p className="mt-1 text-secondary text-warn">{t("servers.mods.noRoom")}</p>}
    </section>
  )
}

function ModList({ mods }: { mods: ServerMod[] }) {
  return <ul className="mt-2 space-y-2">{mods.map((mod) => <ModLine key={mod.id} mod={mod} />)}</ul>
}

/** One mod: its name and what is new about it, then who made it, where it comes from, its version and size. */
function ModLine({ mod }: { mod: ServerMod }) {
  const t = useT()
  const facts = [mod.creator, SOURCES[mod.source] ?? t("servers.mods.own"), mod.version, formatBytes(mod.size), mod.license]
  const link = "cursor-pointer text-caption text-fg-3 underline hover:text-fg"
  return (
    <li>
      <p className="flex flex-wrap items-baseline gap-x-2 text-secondary">
        <bdi className="font-medium break-all text-fg">{mod.name}</bdi>
        {mod.news && <span className="text-caption text-accent">{t(mod.news === "new" ? "servers.mods.new" : "servers.mods.changed")}</span>}
      </p>
      <p className="text-caption break-words text-fg-3"><bdi>{facts.filter(Boolean).join(" · ")}</bdi></p>
      <p className="flex gap-3">
        {mod.page && <button type="button" className={link} onClick={() => openLink(mod.page)}>{t("servers.mods.page")}</button>}
        {mod.report && <button type="button" className={link} onClick={() => openLink(mod.report)}>{t("servers.mods.report")}</button>}
      </p>
    </li>
  )
}
