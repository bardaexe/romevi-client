// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useChat } from "@romevi/social"
import { LifeBuoy, LogIn, Users } from "lucide-react"
import { useEffect } from "react"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { useAccount } from "@/state/account"

/** Without a sign-in: what the friends list or Support would show, and the way to sign in. */
export function SignedOut({ what, className }: { what: "friends" | "support"; className?: string }) {
  const t = useT()
  const { signingIn, error, signIn } = useAccount()
  const { show } = useChat()
  // The next account starts on its list, not on a conversation of the last one.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => show(null), [])
  const Icon = what === "friends" ? Users : LifeBuoy
  return (
    <div className={cn("flex flex-col items-start gap-1", className)}>
      <Icon className="mb-2 size-6 text-fg-4" strokeWidth={1.5} aria-hidden />
      <p className="text-body font-medium text-fg">{t(`signedOut.${what}.title`)}</p>
      <p className="text-secondary text-fg-3">{signingIn ? t("signedOut.waiting") : t(`signedOut.${what}.body`)}</p>
      <Button size="sm" variant="primary" className="mt-3" disabled={signingIn} onClick={() => void signIn()}>
        {signingIn ? <Spinner className="size-3.5 text-white" /> : <LogIn />} {t("signedOut.signIn")}
      </Button>
      {error && <p className="pt-2 text-secondary text-bad">{error}</p>}
    </div>
  )
}
