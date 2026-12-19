// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { LogIn, MailWarning, MessageSquare } from "lucide-react"
import type { ReactNode } from "react"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { SupportTicket } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useAccount } from "@/state/account"
import { useStore } from "@/state/store"

/** The friends list's small icon button, the same in this sheet. */
export const iconButton =
  "grid size-8 shrink-0 cursor-pointer place-items-center rounded-md text-fg-3 transition-colors duration-150 hover:bg-fill-3 hover:text-fg active:translate-y-px disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-4"

export const labelClass = "text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase"

/** A section's label, with its count. */
export function Label({ children, count }: { children: ReactNode; count?: number }) {
  return (
    <div className={cn("flex items-baseline gap-1.5 pt-5 pb-1.5 ps-[22px]", labelClass)}>
      {children}
      {!!count && <span className="tracking-normal tabular-nums">{count}</span>}
    </div>
  )
}

/** A page on the portal, by its path. */
export function usePortalPage() {
  const portal = useStore((s) => s.snap?.brand.portal ?? null)
  return (path: string) => portal && openLink(`${portal}${path}`)
}

/** Signed out: what the sheet would show, and the way to sign in. */
export function SignIn() {
  const t = useT()
  const { signingIn, error, signIn } = useAccount()
  return (
    <div className="flex flex-col items-start gap-1 px-[22px] pt-5">
      <MessageSquare className="mb-2 size-6 text-fg-4" strokeWidth={1.5} aria-hidden />
      <p className="text-body font-medium text-fg">{t("inbox.signedOut.title")}</p>
      <p className="text-secondary text-fg-3">{signingIn ? t("friends.signedOut.waiting") : t("inbox.signedOut.body")}</p>
      <Button size="sm" variant="primary" className="mt-3" disabled={signingIn} onClick={() => void signIn()}>
        {signingIn ? <Spinner className="size-3.5 text-white" /> : <LogIn />} {t("friends.signedOut.signIn")}
      </Button>
      {error && <p className="pt-2 text-secondary text-bad">{error}</p>}
    </div>
  )
}

/** The portal's notice for an account whose email is not confirmed yet (its VerifyBanner). */
export function EmailNotice() {
  const t = useT()
  const account = useAccount((s) => s.account)
  const page = usePortalPage()
  if (!account || account.trusted) return null
  return (
    <div className="mx-[14px] mt-3 flex gap-2.5 rounded-lg border border-line bg-fill-1 px-3 py-2.5">
      <MailWarning className="mt-0.5 size-4 shrink-0 text-warn" aria-hidden />
      <div className="min-w-0">
        <p className="text-secondary font-medium text-fg">{t("inbox.email.title")}</p>
        <p className="text-caption text-fg-3">{t("inbox.email.body")}</p>
        <button className="mt-1 cursor-pointer text-caption font-medium text-accent-fg hover:underline" onClick={() => page("/account")}>
          {t("inbox.email.action")}
        </button>
      </div>
    </div>
  )
}

/** The portal's status tags for a ticket: Answered in accent, Open in warn, Closed quiet. */
const TICKET_TONES: Record<SupportTicket["status"], string> = {
  answered: "border-accent/40 text-accent-fg",
  open: "border-warn/45 text-warn",
  closed: "border-line-2 text-fg-3",
}

/** A ticket's status, as the portal's small outlined tag. */
export function TicketStatus({ status }: { status: SupportTicket["status"] }) {
  const t = useT()
  return (
    <span className={cn("inline-flex h-5 shrink-0 items-center gap-1.5 rounded-[4px] border px-1.5 text-[11px] leading-none font-semibold whitespace-nowrap", TICKET_TONES[status])}>
      {t(`inbox.ticket.${status}`)}
    </span>
  )
}
