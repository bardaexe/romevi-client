// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Direction } from "radix-ui"
import { lazy, Suspense, useEffect, useLayoutEffect, useState, useSyncExternalStore, type ReactNode } from "react"
import { Toaster } from "sonner"
import { onLauncherChange } from "@/api/snapshot"
import { onOverlayShown, overlayShown } from "@/api/social-link"
import { TooltipProvider } from "@/components/ui/tooltip"
import { ServersView } from "@/features/servers/servers-view"
import { useOpenProfile } from "@/features/social/open-profile"
import { SignedOut } from "@/features/social/signed-out"
import { isRtl, useLocale, useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { useAccount } from "@/state/account"
import { scheduleRefresh } from "@/state/refresh"
import { useStore } from "@/state/store"
import { Bar } from "./bar"
import { useCompact, useSavedShape } from "./compact"
import { FriendsColumn, Shape } from "./friends-column"
import { useGiveWay } from "./give-way"
import { clearOpening, tellDrawn } from "./opening"
import { loadGame, loadProfile, loadSettings, warm } from "./warm"
import { useWayBack } from "./way-back"

// The first picture is the bar, Servers and the friends' column: the rest is in files of its own.
const GameTab = lazy(() => loadGame().then((loaded) => ({ default: loaded.GameTab })))
const OverlaySettingsView = lazy(() => loadSettings().then((loaded) => ({ default: loaded.OverlaySettingsView })))
const Profile = lazy(() => loadProfile().then((loaded) => ({ default: loaded.Profile })))
const Questions = lazy(() => import("./questions").then((loaded) => ({ default: loaded.Questions })))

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
        frame = requestAnimationFrame(() => void tellDrawn().then(warm))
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
  const [settled, setSettled] = useState(false)
  useSavedShape(shown)
  useWayBack(shown)
  useGiveWay()
  useLayoutEffect(clearOpening, [])
  // Nothing that only may come over the page is drawn with the first picture.
  useEffect(() => setSettled(true), [])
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
        <Shell shown={shown}>{shown && <Page ready={ready} />}</Shell>
        {settled && (
          <Suspense>
            <Questions shown={shown} ready={ready} />
          </Suspense>
        )}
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
            {signedIn ? <FriendsColumn /> : <div className="h-full border-s border-line">{loaded ? <SignIn /> : <Shape />}</div>}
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

/** The tab's page, or the profile opened over it. Servers needs nothing of the launcher's state to draw. */
function Page({ ready }: { ready: boolean }) {
  const view = useStore((s) => s.view)
  const profile = useOpenProfile((s) => s.user)
  if (!profile && view !== "library" && view !== "settings") return <ServersView />
  if (!ready) return null
  return <Suspense>{profile ? <Profile user={profile} /> : view === "library" ? <GameTab /> : <OverlaySettingsView />}</Suspense>
}
