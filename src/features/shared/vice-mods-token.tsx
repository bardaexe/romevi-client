// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ExternalLink } from "lucide-react"
import { useState, type FormEvent } from "react"
import { toast } from "sonner"
import { openLink } from "@/api/links"
import { saveViceModsToken } from "@/api/settings"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { isOverlay } from "@/lib/shell"

/** Where a player creates their token. */
export const TOKEN_PAGE = "https://vicemods6.com/settings/creator"
const FORM = "vice-mods-token"

interface Props {
  title: string
  /** Vice Mods no longer accepts the token there was. */
  ended: boolean
  onSaved(): void
  onCancel(): void
}

/**
 * Asks for the player's own token for Vice Mods VI. What they type goes to the launcher and out of this
 * window's memory once it is kept. Over the game there is no field, as the game sees every key there.
 */
export function ViceModsDialog({ title, ended, onSaved, onCancel }: Props) {
  const t = useT()
  const [token, setToken] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const save = async (event: FormEvent) => {
    event.preventDefault()
    setBusy(true)
    setError(null)
    try {
      await saveViceModsToken(token)
      setToken("")
      toast.success(t("servers.viceMods.saved"))
      onSaved()
    } catch (reason) {
      setError(String(reason))
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && onCancel()}
      title={title}
      description={t("servers.viceMods.why")}
      footer={
        <>
          {!isOverlay && (
            <Button type="submit" form={FORM} variant="primary" disabled={busy || !token.trim()}>
              {busy && <Spinner />}
              {t("servers.viceMods.save")}
            </Button>
          )}
          <Button variant="ghost" className="me-auto" disabled={busy} onClick={onCancel}>{t("servers.permissions.cancel")}</Button>
        </>
      }
    >
      {ended && <p className="mb-3 text-body text-warn">{t("servers.viceMods.ended")}</p>}
      {isOverlay ? <p className="text-body text-fg-2">{t("servers.viceMods.inGame")}</p> : (
        <form id={FORM} onSubmit={(event) => void save(event)} className="space-y-3">
          <p className="text-body text-fg-2">{t("servers.viceMods.how")}</p>
          <p className="text-secondary text-fg-2">{t("servers.viceMods.warn")}</p>
          <Button size="sm" onClick={() => openLink(TOKEN_PAGE)} type="button">
            <ExternalLink /> {t("servers.viceMods.open")}
          </Button>
          <label className="block text-secondary text-fg-2">
            {t("servers.viceMods.field")}
            <Input type="password" autoComplete="off" className="mt-1" value={token} disabled={busy} onChange={(event) => setToken(event.target.value)} />
          </label>
          {error && <p role="alert" className="text-secondary text-bad">{error}</p>}
        </form>
      )}
    </Dialog>
  )
}
