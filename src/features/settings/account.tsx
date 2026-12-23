// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ExternalLink, LogIn, LogOut } from "lucide-react"
import { useEffect } from "react"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { isOverlay } from "@/lib/shell"
import { useAccount } from "@/state/account"
import { useStore } from "@/state/store"

/** Settings › Account: who the launcher is signed in as, and signing in or out (romevi/account.rs). */
export function AccountGroups() {
  const t = useT()
  const { account, loaded, signingIn, error, load, signIn, signOut } = useAccount()
  const portal = useStore((s) => s.snap?.brand.portal ?? null)
  useEffect(() => {
    void load()
  }, [load])

  if (!account) {
    return (
      <Group>
        <Row label={t("settings.account.signedOut")} hint={signingIn ? t("settings.account.waiting") : t("settings.account.signedOutHint")}>
          <Button size="sm" variant="primary" disabled={!loaded || signingIn} onClick={() => void signIn()}>
            {signingIn ? <Spinner className="text-current" /> : <LogIn />} {t("settings.account.signIn")}
          </Button>
        </Row>
        {error && <p className="px-4 pb-3 text-secondary text-bad">{error}</p>}
      </Group>
    )
  }
  const developer = account.roles.includes("developer") || account.roles.includes("admin")
  return (
    <Group>
      <Row
        label={
          <span className="flex items-center gap-2">
            {account.nickname}
            {developer && <span className="rounded-full bg-accent/15 px-2 py-0.5 text-caption text-accent">{t("settings.account.developer")}</span>}
          </span>
        }
        hint={t("settings.account.signedInAs", { username: account.username })}
      >
        <Button size="sm" variant="ghost" onClick={() => void signOut()}>
          <LogOut /> {t("settings.account.signOut")}
        </Button>
      </Row>
      {!account.trusted && <Row label={t("settings.account.untrusted")} hint={t("settings.account.untrustedHint")} />}
      {portal && !isOverlay && (
        <Row label={t("settings.account.manage")} hint={t("settings.account.manageHint")}>
          <Button size="sm" variant="ghost" onClick={() => openLink(`${portal}/account`)}>
            <ExternalLink /> {t("settings.account.open")}
          </Button>
        </Row>
      )}
    </Group>
  )
}
