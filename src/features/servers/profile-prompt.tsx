// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { AlertTriangle, Check } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import { profileAnswer } from "@/api/account"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { Trans, useT } from "@/i18n"
import type { ProfileField, ProfilePrompt } from "@/lib/types"
import { useStore } from "@/state/store"

/** Milliseconds in a second. */
const MS_PER_SECOND = 1000
/** How often the countdown is redrawn, in milliseconds. */
const TICK_MS = 500

/** The fields every server gets: shown as always shared, never a choice. */
export const ALWAYS_SHARED: readonly ProfileField[] = ["avatar", "username", "nickname"]
/** The fields that need the player's own tick: they start unticked. */
const OWN_TICK: readonly ProfileField[] = ["email", "screenshots"]

/** Whether every server gets `field`. */
const always = (field: ProfileField) => ALWAYS_SHARED.includes(field)

/** The fields the player decides that start ticked: all but the email address and screenshots. */
export function initialChoice(prompt: ProfilePrompt): Set<ProfileField> {
  return new Set(prompt.fields.filter((field) => !always(field) && !OWN_TICK.includes(field)))
}

/** Seconds left of `prompt`, counted from when this window first saw it. */
function useSecondsLeft(prompt: ProfilePrompt): number {
  const [deadline] = useState(() => Date.now() + prompt.expires_in * MS_PER_SECOND)
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), TICK_MS)
    return () => clearInterval(timer)
  }, [])
  return Math.max(0, Math.ceil((deadline - now) / MS_PER_SECOND))
}

/**
 * A server asks for some of the player's ROME VI profile (the picture, username and nickname are
 * always shared, and listed so) (src-tauri/src/online/profiles.rs). The
 * launcher came to the front for it; the game shows the same prompt, and an answer in either
 * settles both. The server is named as the portal lists it. Closing the dialog answers nothing.
 */
export function ProfilePromptDialog() {
  const prompt = useStore((s) => s.snap?.profile_prompt ?? null)
  if (!prompt) return null
  // A new prompt starts afresh: its own choices and its own clock.
  return <PromptDialog key={prompt.id} prompt={prompt} />
}

export function PromptDialog({ prompt }: { prompt: ProfilePrompt }) {
  const t = useT()
  const [chosen, setChosen] = useState(() => initialChoice(prompt))
  const [neverAsk, setNeverAsk] = useState(false)
  const [busy, setBusy] = useState(false)
  const left = useSecondsLeft(prompt)

  const send = async (share: ProfileField[], dismiss: boolean) => {
    setBusy(true)
    try {
      await profileAnswer({ id: prompt.id, share, never_ask: neverAsk && !dismiss, dismiss })
    } catch (error) {
      toast.error(t("servers.profile.failed", { error: String(error) }))
    } finally {
      setBusy(false)
    }
  }
  const toggle = (field: ProfileField) =>
    setChosen((now) => {
      const next = new Set(now)
      if (next.has(field)) next.delete(field)
      else next.add(field)
      return next
    })
  const given = prompt.fields.filter(always)
  const shared = prompt.fields.filter((field) => always(field) || chosen.has(field))

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && void send([], true)}
      eyebrow={t("servers.profile.eyebrow")}
      title={t("servers.profile.title")}
      description={<Trans k="servers.profile.asks" values={{ server: prompt.server }} tags={{ b: (s) => <span className="font-semibold text-fg">{s}</span> }} />}
      footer={
        <>
          <Button variant="primary" disabled={busy || shared.length === 0} onClick={() => void send(shared, false)}>
            {busy && <Spinner />}
            {t("servers.profile.share")}
          </Button>
          <Button variant="ghost" disabled={busy} onClick={() => void send(given, false)}>
            {t("servers.profile.refuse")}
          </Button>
          <span className="me-auto text-caption text-fg-3 tabular-nums">{t("servers.profile.timeLeft", { seconds: left })}</span>
        </>
      }
    >
      <div className="space-y-1">
        {given.map((field) => (
          <div key={field} className="-mx-2 flex items-center gap-2.5 px-2 py-2 text-body text-fg">
            <Check aria-hidden className="size-4 text-fg-3" />
            {t(`servers.profile.fields.${field}`)}
            <span className="ms-auto text-caption text-fg-3">{t("servers.profile.always")}</span>
          </div>
        ))}
        {prompt.fields.filter((field) => !always(field)).map((field) => (
          <label key={field} className="-mx-2 flex cursor-pointer items-center gap-2.5 rounded-md px-2 py-2 text-body text-fg hover:bg-fill-2">
            <input
              type="checkbox"
              checked={chosen.has(field)}
              disabled={busy || (field === "email" && !prompt.email_verified)}
              onChange={() => toggle(field)}
              className="size-4"
            />
            {t(`servers.profile.fields.${field}`)}
          </label>
        ))}
      </div>
      {prompt.fields.includes("email") && (
        <p className="mt-3 flex items-start gap-2 rounded-md border border-warn/35 bg-warn/10 px-3 py-2.5 text-secondary text-warn">
          <AlertTriangle aria-hidden className="mt-0.5 size-4 shrink-0" />
          {t("servers.profile.emailWarning")}
        </p>
      )}
      {prompt.fields.includes("screenshots") && (
        <p className="mt-3 flex items-start gap-2 rounded-md border border-warn/35 bg-warn/10 px-3 py-2.5 text-secondary text-warn">
          <AlertTriangle aria-hidden className="mt-0.5 size-4 shrink-0" />
          {t("servers.profile.screenshotsWarning")}
        </p>
      )}
      <label className="mt-4 flex cursor-pointer items-center gap-2.5 text-body text-fg-2">
        <input type="checkbox" checked={neverAsk} disabled={busy} onChange={(e) => setNeverAsk(e.target.checked)} className="size-4" />
        {t("servers.profile.neverAsk")}
      </label>
      <p className="mt-3 text-secondary text-fg-3">{t("servers.profile.later")}</p>
    </Dialog>
  )
}
