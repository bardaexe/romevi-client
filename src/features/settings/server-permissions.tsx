// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useCallback, useEffect, useState } from "react"
import { profileShare, profileShares } from "@/api/account"
import { changePermission, endCapture, forgetServer, signOutViceMods, takePermissionBack } from "@/api/settings"
import type { ProfileField, ProfileShares, RunningCapture, ServerPermissions } from "@/api/types/permissions"
import { Button } from "@/components/ui/button"
import { Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { formatBytes, intlLocale, useT } from "@/i18n"
import { ViceModsDialog } from "@/features/shared/vice-mods-token"
import { wholeMegabytes } from "@/lib/whole-megabytes"
import { run, scheduleRefresh } from "@/state/refresh"
import { useStore } from "@/state/store"

/** The words for each kind that is one thing; a site is named by itself. */
const NAMES = {
  microphone: "servers.permissions.microphone",
  screen: "servers.permissions.screen",
  screenshots: "servers.permissions.screenshots",
  late_files: "servers.permissions.lateFiles",
  email: "servers.permissions.email",
  about: "servers.permissions.about",
} as const
const FIELDS: readonly ProfileField[] = ["email", "about"]
const MS_PER_SECOND = 1000

type Answer = ServerPermissions["answers"][number]
type Fields = ProfileShares["servers"][number]["fields"]

/** `at` (Unix seconds) as the player's language writes a date and a time. */
function when(at: number): string {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * MS_PER_SECOND))
}

/** The servers with an answer here or on the portal, by name. */
export function together(here: ServerPermissions[], shares: ProfileShares | null): { entry: ServerPermissions; fields: Fields }[] {
  const answered = (shares?.servers ?? []).filter((one) => FIELDS.some((field) => one.fields[field]))
  const fieldsOf = new Map(answered.map((one) => [one.server_id, one.fields]))
  const known = new Set(here.map((entry) => entry.server))
  const only = answered
    .filter((one) => !known.has(one.server_id))
    .map((one): ServerPermissions => ({ server: one.server_id, name: one.name, answers: [], files_bytes: null, mods: null, last_screenshot: null, late_files_bytes: null }))
  return [...here, ...only].map((entry) => ({ entry, fields: fieldsOf.get(entry.server) ?? {} })).sort((a, b) => a.entry.name.localeCompare(b.entry.name))
}

function Line({ name, note, children }: { name: string; note?: string; children: React.ReactNode }) {
  return (
    <li className="flex min-h-9 items-center justify-between gap-3">
      <span className="min-w-0">
        <span className="block truncate text-secondary text-fg-2" title={name}>{name}</span>
        {note && <span className="block text-caption text-fg-3">{note}</span>}
      </span>
      <span className="flex shrink-0 items-center gap-2">{children}</span>
    </li>
  )
}

function AnswerLine({ entry, answer }: { entry: ServerPermissions; answer: Answer }) {
  const t = useT()
  const limit = useStore((x) => x.snap!.late_files_limit)
  const name = answer.kind === "site" ? (answer.what ?? "").replace("https://", "") : t(NAMES[(answer.what ?? answer.kind) as keyof typeof NAMES])
  const last = answer.kind === "screenshots" ? (entry.last_screenshot === null ? t("settings.permissions.noScreenshot") : t("settings.permissions.lastScreenshot", { when: when(entry.last_screenshot) })) : undefined
  const late = answer.kind === "late_files" && entry.late_files_bytes !== null ? t("settings.permissions.lateFiles", { used: formatBytes(entry.late_files_bytes), limit: wholeMegabytes(limit) }) : undefined
  return (
    <Line name={name} note={last ?? late}>
      {answer.visit ? (
        <>
          <span className="text-secondary text-fg-3">{t("settings.permissions.visit")}</span>
          <Button size="sm" variant="ghost" onClick={() => void run(takePermissionBack(entry.server, answer.kind, answer.what))}>{t("settings.permissions.takeBack")}</Button>
        </>
      ) : (
        <Switch checked={answer.allowed} onCheckedChange={(allow) => void run(changePermission(entry.server, answer.kind, answer.what, allow))} aria-label={name} />
      )}
    </Line>
  )
}

/** The yes to the server's mods, taken back as a whole. */
function ModsLine({ server, mods }: { server: string; mods: NonNullable<ServerPermissions["mods"]> }) {
  const t = useT()
  const name = t("servers.mods.name", { count: mods.count })
  return (
    <Line name={name} note={mods.programs > 0 ? t("settings.permissions.modsPrograms", { count: mods.programs }) : t("settings.permissions.mods")}>
      <Switch checked onCheckedChange={() => void run(changePermission(server, "mods", undefined, false))} aria-label={name} />
    </Line>
  )
}

function ServerCard({ entry, fields, onShare }: { entry: ServerPermissions; fields: Fields; onShare(server: string, field: ProfileField, allow: boolean): void }) {
  const t = useT()
  const shots = entry.last_screenshot !== null && !entry.answers.some((answer) => answer.kind === "screenshots")
  return (
    <section className="py-3" aria-label={entry.name}>
      <header className="flex items-center justify-between gap-3">
        <h4 className="min-w-0 truncate text-body font-semibold text-fg" title={entry.name}>{entry.name}</h4>
        <Button size="sm" variant="ghost" onClick={() => void run(forgetServer(entry.server))}>{t("settings.permissions.forget")}</Button>
      </header>
      <ul className="mt-1">
        {entry.files_bytes !== null && (
          <Line name={t("servers.permissions.files")} note={t("settings.permissions.files", { size: formatBytes(entry.files_bytes) })}>
            <Switch checked onCheckedChange={() => void run(changePermission(entry.server, "files", undefined, false))} aria-label={t("servers.permissions.files")} />
          </Line>
        )}
        {entry.mods && <ModsLine server={entry.server} mods={entry.mods} />}
        {entry.answers.map((answer) => <AnswerLine key={`${answer.kind} ${answer.what ?? ""}`} entry={entry} answer={answer} />)}
        {FIELDS.filter((field) => fields[field]).map((field) => (
          <Line key={field} name={t(NAMES[field])} note={t("settings.permissions.onPortal")}>
            <Switch checked={fields[field] === "shared"} onCheckedChange={(allow) => onShare(entry.server, field, allow)} aria-label={t(NAMES[field])} />
          </Line>
        ))}
      </ul>
      {shots && <p className="text-caption text-fg-3">{t("settings.permissions.lastScreenshot", { when: when(entry.last_screenshot!) })}</p>}
    </section>
  )
}

/** A recording that runs now, with its End: nothing in the game shows it. */
function RunningLine({ running }: { running: RunningCapture }) {
  const t = useT()
  const since = when(running.since)
  return (
    <li className="flex items-center justify-between gap-3">
      <span className="min-w-0 text-secondary text-fg">
        {running.kind === "screen" ? t("settings.permissions.runningScreen", { server: running.name, since }) : t("settings.permissions.runningMicrophone", { server: running.name, since })}
      </span>
      <Button size="sm" variant="danger" onClick={() => void run(endCapture(running.server, running.id))}>{t("settings.permissions.end")}</Button>
    </li>
  )
}

/** What the portal keeps, read when the section opens and after a change. */
function useProfileShares() {
  const [shares, setShares] = useState<ProfileShares | null>(null)
  const [failed, setFailed] = useState(false)
  const read = useCallback(async () => {
    try {
      setShares(await profileShares())
      setFailed(false)
    } catch {
      setFailed(true)
    }
  }, [])
  useEffect(() => void read(), [read])
  const share = (server: string, field: ProfileField, allow: boolean) => void run(profileShare(server, field, allow)).then(read)
  return { shares, failed, share }
}

/** The player's token for Vice Mods: whether there is one, and adding or removing it. Never the token itself. */
function ViceModsRow({ there }: { there: boolean }) {
  const t = useT()
  const [adding, setAdding] = useState(false)
  return (
    <Row label={t("settings.permissions.viceMods")} hint={t(there ? "settings.permissions.viceModsKept" : "settings.permissions.viceModsNone")}>
      {there
        ? <Button size="sm" onClick={() => void run(signOutViceMods())}>{t("settings.permissions.viceModsRemove")}</Button>
        : <Button size="sm" onClick={() => setAdding(true)}>{t("settings.permissions.viceModsAdd")}</Button>}
      {adding && <ViceModsDialog title={t("settings.permissions.viceMods")} ended={false} onSaved={() => { setAdding(false); scheduleRefresh() }} onCancel={() => setAdding(false)} />}
    </Row>
  )
}

/** The rows of Settings › General › Privacy about servers, in a Group: the recordings that run now, then every server with the player's answers, all of which can change at once, also while they play there. */
export function ServerPermissionRows() {
  const t = useT()
  const here = useStore((x) => x.snap!.server_permissions)
  const running = useStore((x) => x.snap!.captures_running)
  const viceMods = useStore((x) => x.snap!.vice_mods_signed_in)
  const { shares, failed, share } = useProfileShares()
  const servers = together(here, shares)
  return (
    <>
      <Row label={t("settings.permissions.title")} hint={t("settings.permissions.hint")} />
      <section className="py-3" aria-live="polite">
        <h4 className="text-body font-semibold text-fg">{t("settings.permissions.running")}</h4>
        {running.length === 0 ? (
          <p className="text-secondary text-fg-3">{t("settings.permissions.runningNone")}</p>
        ) : (
          <ul className="mt-2 space-y-2">{running.map((one) => <RunningLine key={`${one.server} ${one.id}`} running={one} />)}</ul>
        )}
      </section>
      {servers.map(({ entry, fields }) => <ServerCard key={entry.server} entry={entry} fields={fields} onShare={share} />)}
      {servers.length === 0 && <p className="py-3 text-secondary text-fg-3">{t("settings.permissions.none")}</p>}
      <ViceModsRow there={viceMods} />
      {failed && <p className="py-3 text-secondary text-fg-3">{t("settings.permissions.portalDown")}</p>}
    </>
  )
}
