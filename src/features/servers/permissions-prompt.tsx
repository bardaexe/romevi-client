// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronDown } from "lucide-react"
import { useCallback, useEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { joinAnswer } from "@/api/play"
import type { FilesChoice, JoinPrompt, PermissionChoice, Wish, WishAnswer } from "@/api/types/permissions"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { formatBytes, formatNumber, useT } from "@/i18n"
import { wholeMegabytes } from "@/lib/whole-megabytes"
import { cn } from "@/lib/utils"
import { useStore } from "@/state/store"
import { hasPrograms, ModsBlock } from "./mods-block"
import { moveRows, PermissionRow } from "./permission-row"
import { ServerWords } from "./server-words"
import { ViceModsDialog } from "@/features/shared/vice-mods-token"

/** Join takes no press for this long after the window comes up: a press meant for something else is no answer. */
export const ARMED_AFTER_MS = 1000

/** The words of each kind that has a row of its own. */
const ROWS = {
  microphone: { name: "servers.permissions.microphone", means: "servers.permissions.microphoneMeans", warns: "servers.permissions.recordWarns" },
  screen: { name: "servers.permissions.screen", means: "servers.permissions.screenMeans", warns: "servers.permissions.recordWarns" },
  screenshots: { name: "servers.permissions.screenshots", means: "servers.permissions.screenshotsMeans", warns: "servers.permissions.screenshotsWarns" },
  email: { name: "servers.permissions.email", means: "servers.permissions.emailMeans", warns: "servers.permissions.emailWarns" },
  about: { name: "servers.permissions.about", means: "servers.permissions.aboutMeans", warns: null },
  late_files: { name: "servers.permissions.lateFiles", means: "servers.permissions.lateFilesMeans", warns: null },
} as const
type RowName = keyof typeof ROWS

/** A wish's name here: its kind, or which one of it. */
const nameOf = (wish: Wish): string => wish.what ?? wish.kind

/** What a wish starts on: allowed, and shown as such; but not the email address, which cannot be taken back from a server that got it. */
const preset = (wish: Wish): PermissionChoice => (wish.what === "email" ? "refuse" : "allow")
const choiceOf = (wish: Wish, chosen: Record<string, PermissionChoice>): PermissionChoice => chosen[nameOf(wish)] ?? preset(wish)

/** The answers sent for `wishes`: the preset where the player chose nothing, and none for what cannot be given. */
export function answersFor(prompt: JoinPrompt, chosen: Record<string, PermissionChoice>): WishAnswer[] {
  return prompt.wishes
    .filter((wish) => wish.what !== "email" || prompt.email_verified)
    .map((wish) => ({ kind: wish.kind, ...(wish.what ? { what: wish.what } : {}), choice: choiceOf(wish, chosen) }))
}

/** The one choice `sites` share, or null when they differ. */
export function sharedChoice(sites: Wish[], chosen: Record<string, PermissionChoice>): PermissionChoice | null {
  const choices = new Set(sites.map((site) => choiceOf(site, chosen)))
  return choices.size === 1 ? [...choices][0] : null
}

/**
 * The one window before a join (src-tauri/src/online/join_prompt.rs): the files to download, and everything
 * the server asks the player to allow, each on its own. All but the email address starts on Allow, which counts
 * only once the player presses Join, and the button says so. The server's mods are one thing: joining allows all of them, Cancel none, and with programs
 * among them the focus is on Cancel. While the player plays nothing is asked.
 */
export function PermissionsPromptDialog() {
  const prompt = useStore((s) => s.snap?.job.join_prompt ?? null)
  if (!prompt) return null
  if (prompt.vice_mods) return <TokenStep key={prompt.id} prompt={prompt} ended={prompt.vice_mods === "ended"} />
  return <PermissionsDialog key={prompt.id} prompt={prompt} />
}

/** The step for the player's token for Vice Mods: the join goes on once it is saved. */
function TokenStep({ prompt, ended }: { prompt: JoinPrompt; ended: boolean }) {
  const t = useT()
  const answer = async (cancel: boolean) => {
    try {
      await joinAnswer({ id: prompt.id, cancel, files: null, wishes: [], restart: false })
      if (cancel) toast(t("servers.mods.needed"))
    } catch (error) {
      toast.error(t("servers.permissions.failed", { error: String(error) }))
    }
  }
  return <ViceModsDialog title={t("servers.viceMods.title", { server: prompt.name })} ended={ended} onSaved={() => void answer(false)} onCancel={() => void answer(true)} />
}

export function PermissionsDialog({ prompt }: { prompt: JoinPrompt }) {
  const t = useT()
  const [files, setFiles] = useState<FilesChoice | null>(prompt.files && "always")
  const [chosen, setChosen] = useState<Record<string, PermissionChoice>>({})
  const [busy, setBusy] = useState(false)
  const [armed, setArmed] = useState(false)
  // Also after the button changed what it does: the press may have been meant for what it said before.
  useEffect(() => {
    setArmed(false)
    const timer = setTimeout(() => setArmed(true), ARMED_AFTER_MS)
    return () => clearTimeout(timer)
  }, [prompt.restart])

  const risky = hasPrograms(prompt) || prompt.try_again !== null
  const cancelButton = useCallback((button: HTMLButtonElement | null) => { if (risky) button?.focus() }, [risky])
  const joinButton = useRef<HTMLButtonElement>(null)
  const joinFirst = prompt.mods !== null && !risky
  // It takes the focus once it takes a press, unless the player is at something else by then.
  useEffect(() => {
    if (armed && joinFirst && !document.activeElement?.closest("button, a, input")) joinButton.current?.focus()
  }, [armed, joinFirst])

  const ready = armed && !busy
  const send = async (cancel: boolean) => {
    setBusy(true)
    try {
      await joinAnswer(cancel ? { id: prompt.id, cancel, files: null, wishes: [], restart: false } : { id: prompt.id, cancel, files, wishes: answersFor(prompt, chosen), restart: prompt.restart })
      if (cancel && prompt.mods) toast(t("servers.mods.needed"))
    } catch (error) {
      toast.error(t("servers.permissions.failed", { error: String(error) }))
      setBusy(false)
    }
  }
  const choose = (wishes: Wish[], choice: PermissionChoice) => setChosen((now) => ({ ...now, ...Object.fromEntries(wishes.map((wish) => [nameOf(wish), choice])) }))
  const rows = prompt.wishes.filter((wish) => nameOf(wish) in ROWS)
  const sites = prompt.wishes.filter((wish) => wish.kind === "site")
  const asks = prompt.files !== null || prompt.mods !== null || prompt.wishes.length > 0
  const title = () => {
    if (prompt.try_again !== null) return t("servers.mods.crashed", { name: prompt.try_again })
    return t(asks ? "servers.permissions.title" : "servers.permissions.titleRestart", { server: prompt.name })
  }
  const joinText = () => {
    if (prompt.mods) return t(risky ? "servers.mods.joinRisky" : "servers.mods.join")
    if (prompt.try_again !== null) return t("servers.mods.again")
    const allows = answersFor(prompt, chosen).some((answer) => answer.choice !== "refuse")
    if (allows) return t(prompt.restart ? "servers.permissions.allowRestartJoin" : "servers.permissions.allowJoin")
    return t(prompt.restart ? "servers.permissions.restartJoin" : "servers.permissions.join")
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && void send(true)}
      className="w-[min(680px,calc(100vw-48px))]"
      eyebrow={t("servers.permissions.eyebrow")}
      title={title()}
      description={prompt.wishes.length > 0 ? t(prompt.mods ? "servers.mods.lead" : "servers.permissions.lead") : undefined}
      footer={
        <>
          <Button ref={joinButton} variant={risky ? "danger" : "primary"} disabled={!ready} onClick={() => void send(false)}>
            {busy && <Spinner />}
            {joinText()}
          </Button>
          <Button ref={cancelButton} variant={risky ? "secondary" : "ghost"} className="me-auto" disabled={busy} onClick={() => void send(true)}>{t("servers.permissions.cancel")}</Button>
        </>
      }
    >
      {prompt.restart && <p className="mb-2 text-body text-fg-2">{t("servers.permissions.restart")}</p>}
      <div
        className="divide-y divide-line"
        onKeyDown={(event) => {
          if (event.key === "Enter" && event.ctrlKey && ready) void send(false)
          else moveRows(event)
        }}
      >
        {prompt.mods && <ModsBlock mods={prompt.mods} />}
        {prompt.files && <FilesRow files={prompt.files} value={files} onChange={setFiles} />}
        {rows.map((wish, index) => (
          <WishRow key={nameOf(wish)} wish={wish} prompt={prompt} first={!prompt.files && index === 0} value={choiceOf(wish, chosen)} onChange={(choice) => choose([wish], choice)} />
        ))}
        {sites.length > 0 && <SitesRow sites={sites} chosen={chosen} first={!prompt.files && rows.length === 0} onChange={choose} />}
      </div>
    </Dialog>
  )
}

/** One line of sizes: the label, then the value. */
function SizeLine({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-4 py-0.5">
      <span>{label}</span>
      <span className="font-medium text-fg tabular-nums">{value}</span>
    </div>
  )
}

/** The files of this join: always, unless the player chooses otherwise. */
function FilesRow({ files, value, onChange }: { files: NonNullable<JoinPrompt["files"]>; value: FilesChoice | null; onChange(choice: FilesChoice): void }) {
  const t = useT()
  const options = [
    { value: "without", label: t("servers.permissions.filesWithout") },
    { value: "once", label: t("servers.permissions.filesOnce") },
    { value: "always", label: t("servers.permissions.filesAlways") },
  ] as const
  const tooBig = files.free_bytes !== null && files.free_bytes < files.download_bytes
  return (
    <PermissionRow
      first
      name={t("servers.permissions.files")}
      means={
        <>
          <SizeLine label={t("servers.permissions.filesDownload")} value={t("servers.permissions.filesSize", { size: formatBytes(files.download_bytes), files: formatNumber(files.files) })} />
          <SizeLine label={t("servers.permissions.filesTotal")} value={formatBytes(files.total_bytes)} />
          {files.free_bytes !== null && <SizeLine label={t("servers.permissions.filesFree")} value={formatBytes(files.free_bytes)} />}
        </>
      }
      warns={tooBig ? t("servers.permissions.filesNoRoom") : undefined}
      value={value}
      options={options}
      onChange={onChange}
    >
      <p className="mt-1 text-caption text-fg-3">{t("servers.permissions.filesChecked")}</p>
    </PermissionRow>
  )
}

function useChoices(kind: Wish["kind"]): readonly { value: PermissionChoice; label: string }[] {
  const t = useT()
  const refuse = { value: "refuse", label: t("servers.permissions.refuse") } as const
  const visit = { value: "visit", label: t("servers.permissions.visit") } as const
  const allow = { value: "allow", label: t("servers.permissions.allow") } as const
  // The portal keeps a yes to a profile field, and what a server got cannot be taken back.
  return kind === "profile" ? [refuse, allow] : [refuse, visit, allow]
}

function WishRow({ wish, prompt, value, first, onChange }: { wish: Wish; prompt: JoinPrompt; value: PermissionChoice; first: boolean; onChange(choice: PermissionChoice): void }) {
  const t = useT()
  const name = nameOf(wish) as RowName
  const words = ROWS[name]
  const means = name === "late_files" ? t("servers.permissions.lateFilesMeans", { limit: wholeMegabytes(prompt.late_files_limit) }) : t(words.means as Exclude<typeof words.means, "servers.permissions.lateFilesMeans">)
  return (
    <PermissionRow
      first={first}
      name={t(words.name)}
      means={means}
      warns={words.warns ? t(words.warns) : undefined}
      value={value}
      options={useChoices(wish.kind)}
      onChange={onChange}
      instead={name === "email" && !prompt.email_verified ? t("servers.permissions.emailUnconfirmed") : undefined}
    >
      <ServerWords wish={wish} />
    </PermissionRow>
  )
}

/** The sites on the web, one choice for all of them; opened, each has its own. */
function SitesRow({ sites, chosen, first, onChange }: { sites: Wish[]; chosen: Record<string, PermissionChoice>; first: boolean; onChange(wishes: Wish[], choice: PermissionChoice): void }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const choices = useChoices("site")
  return (
    <>
      <PermissionRow
        first={first}
        name={t("servers.permissions.sites", { count: sites.length })}
        means={t("servers.permissions.sitesMeans")}
        value={sharedChoice(sites, chosen)}
        options={choices}
        onChange={(choice) => onChange(sites, choice)}
      >
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="mt-2 flex cursor-pointer items-center gap-1 text-secondary text-fg-2 hover:text-fg">
          <ChevronDown className={cn("size-4 transition-transform", open && "rotate-180")} />
          {open ? t("servers.permissions.sitesHide") : t("servers.permissions.sitesShow")}
        </button>
      </PermissionRow>
      {open && sites.map((site) => (
        <PermissionRow key={site.what} name={(site.what ?? "").replace("https://", "")} means={null} value={choiceOf(site, chosen)} options={choices} onChange={(choice) => onChange([site], choice)}>
          <ServerWords wish={site} />
        </PermissionRow>
      ))}
    </>
  )
}
