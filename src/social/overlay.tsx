// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { FriendsRail } from "@romevi/social"
import { ProfileView } from "@romevi/social/profile"
import { ArrowLeft } from "lucide-react"
import { Direction } from "radix-ui"
import { useEffect, useSyncExternalStore, type ReactNode } from "react"
import { Toaster } from "sonner"
import { onLauncherChange } from "@/api/snapshot"
import { onOverlayShown, overlayDrawn, overlayShown } from "@/api/social-link"
import { Country } from "@/components/ui/picture"
import { TooltipProvider } from "@/components/ui/tooltip"
import { ProfilePromptDialog } from "@/features/servers/profile-prompt"
import { ServersView } from "@/features/servers/servers-view"
import { SwitchNotice } from "@/features/servers/connect-link"
import { OtherMods } from "@/features/servers/other-mods"
import { TelemetryNotice } from "@/features/shared/telemetry-notice"
import { useOpenProfile } from "@/features/social/open-profile"
import { SignedOut } from "@/features/social/signed-out"
import { isRtl, useLocale, useT } from "@/i18n"
import { PAGE_COLUMN } from "@/lib/layout"
import { cn } from "@/lib/utils"
import { useAccount } from "@/state/account"
import { scheduleRefresh } from "@/state/refresh"
import { useStore } from "@/state/store"
import { Bar } from "./bar"
import { useCompact, useSavedShape } from "./compact"
import { GameTab } from "./game-tab"
import { useGiveWay } from "./give-way"
import { InvitedJoin } from "./invited"
import { Notices } from "./notices"
import { OverlaySettingsView } from "./settings-tab"
import { useWayBack } from "./way-back"

/** Every width: the friends list always shows, beside every page. */
const ALWAYS = "all"

/** Where notices show over the open overlay: the bar's buttons stay free. */
const UNDER_THE_BAR = { top: 76, right: 16 }

/**
 * Whether the overlay is wanted open. At every word of the program about it, a change of its shape
 * included, it waits for a picture of the new state: it is told once the page draws for it.
 */
function useShown(): boolean {
  const shown = useSyncExternalStore(onOverlayShown, overlayShown)
  useEffect(() => {
    let frame = 0
    const draws = () => {
      cancelAnimationFrame(frame)
      // Two frames on: the first may still be of the page before this change.
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => void overlayDrawn(overlayShown()))
      })
    }
    draws()
    const stop = onOverlayShown(draws)
    return () => {
      stop()
      cancelAnimationFrame(frame)
    }
  }, [])
  return shown
}

/**
 * ROME VI over the game: a bar with the tabs, the tab's page, and the portal's friends list
 * down the edge with conversations in its place. On Friends the game shows beside the list. Closed,
 * only its notices are drawn.
 */
export function Overlay() {
  const t = useT()
  const shown = useShown()
  const rtl = isRtl(useLocale())
  const ready = useStore((s) => s.snap !== null)
  useSavedShape(shown)
  useWayBack(shown)
  useGiveWay()
  useEffect(() => {
    let off: (() => void) | undefined
    void onLauncherChange(scheduleRefresh).then((stop) => {
      off = stop
      scheduleRefresh()
    })
    return () => off?.()
  }, [])
  return (
    <Direction.Provider dir={rtl ? "rtl" : "ltr"}>
      <TooltipProvider>
        <Shell shown={shown}>{shown && ready && <Page />}</Shell>
        {shown && ready && (
          <>
            <ProfilePromptDialog />
            <TelemetryNotice />
            <OtherMods />
            <InvitedJoin />
          </>
        )}
        {/* Also while it is closed: a switch may be refused after the player went back to the game. */}
        <SwitchNotice />
        <Notices shown={shown} />
        <Toaster position="top-right" offset={shown ? UNDER_THE_BAR : undefined} theme="dark" containerAriaLabel={t("shell.notifications")} toastOptions={{ className: "!glass !rounded-lg !text-fg !border-line !text-[13px]" }} />
      </TooltipProvider>
    </Direction.Provider>
  )
}

/** The frame: the page, and the friends list beside it in either shape. The list stays made while it is closed, so what was being written is kept. */
function Shell({ shown, children }: { shown: boolean; children: ReactNode }) {
  const signedIn = useAccount((s) => s.account !== null)
  const loaded = useAccount((s) => s.loaded)
  const { compact } = useCompact()
  return (
    <div hidden={!shown} className="fixed inset-0">
      <div className={cn("flex h-full flex-col", compact && "overflow-hidden rounded-b-[16px] border border-t-0 border-line")}>
        <Bar />
        <div className="flex min-h-0 flex-1">
          <main className="relative min-w-0 flex-1 overflow-hidden bg-page">{children}</main>
          <div className="w-[clamp(280px,20vw,320px)] shrink-0 bg-page">
            {signedIn ? <FriendsRail media={ALWAYS} className="flex h-full" /> : <div className="h-full border-s border-line">{loaded && <SignIn />}</div>}
          </div>
        </div>
      </div>
    </div>
  )
}

/** Without a sign-in, and what this overlay never does: a server's page could imitate it. */
function SignIn() {
  const t = useT()
  return (
    <>
      <SignedOut what="friends" className="px-[22px] pt-10" />
      <p className="px-[22px] pt-6 text-caption text-fg-4">{t("club.neverAsks")}</p>
    </>
  )
}

/** The tab's page, or the profile opened over it. */
function Page() {
  const view = useStore((s) => s.view)
  const profile = useOpenProfile((s) => s.user)
  if (profile) return <Profile user={profile} />
  if (view === "library") return <GameTab />
  if (view === "settings") return <OverlaySettingsView />
  return <ServersView />
}

/** Someone's profile, as the portal shows it. */
function Profile({ user }: { user: string }) {
  const t = useT()
  const close = useOpenProfile((s) => s.show)
  return (
    <div className="h-full overflow-y-auto bg-page">
      <div className={cn(PAGE_COLUMN, "pt-6 pb-12")}>
        <button onClick={() => close(null)} className="inline-flex cursor-pointer items-center gap-1.5 text-body text-fg-3 hover:text-fg">
          <ArrowLeft className="size-4 rtl:rotate-180" /> {t("common.back")}
        </button>
        <ProfileView key={user} user={user} flag={(region) => <Country code={region} />} />
      </div>
    </div>
  )
}
