// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { setSystemLanguages } from "@/api/settings"
import { onLauncherChange } from "@/api/snapshot"
import { platformName } from "@/api/window"
import { ServersView } from "@/features/servers/servers-view"
import { ConnectLink, SwitchNotice } from "@/features/servers/connect-link"
import { TelemetryNotice } from "@/features/shared/telemetry-notice"
import { useLocalServer } from "@/features/servers/local-server"
import { FriendsButton, FriendsRail } from "@/features/friends/friends-rail"
import { useFriendsPolling } from "@/features/friends/friends-store"
import { InboxButton } from "@/features/inbox/inbox-button"
import { useInboxPolling } from "@/features/inbox/inbox-store"
import { useEffect } from "react"
import { Direction } from "radix-ui"
import { Toaster } from "sonner"
import { AppBackdrop } from "@/app/shell/backdrop"
import { cn } from "@/lib/utils"
import { Brand } from "@/app/shell/brand"
import { OfflineStrip } from "@/app/shell/offline-strip"
import { Sidebar } from "@/app/shell/sidebar/sidebar"
import { TopNav } from "@/app/shell/top-nav"
import { WindowControls } from "@/app/shell/window-controls"
import { TooltipProvider } from "@/components/ui/tooltip"
import { ShareDialog } from "@/features/bench/share-dialog"
import { AssetsPromptDialog } from "@/features/servers/assets-prompt"
import { ProfilePromptDialog } from "@/features/servers/profile-prompt"
import { useSupportPrompt } from "@/features/shared/support-prompt"
import { useAutoplay } from "@/features/library/autoplay"
import { useForcedUpdate } from "@/features/shared/forced-update"
import { DialogHost } from "@/app/dialog-host"
import { isRtl, useLocale, useT } from "@/i18n"
import { LibrarySkeleton, LibraryView } from "@/features/library/library-view"
import { ModsView } from "@/features/mods/mods-view"
import { SettingsView } from "@/features/settings/settings-view"
import { scheduleRefresh } from "@/state/refresh"
import { useStore } from "@/state/store"

export function App() {
  const t = useT()
  const rtl = isRtl(useLocale())
  // Only whether a snapshot came and the platform: the window's frame is not drawn again for every snapshot.
  const ready = useStore((s) => s.snap !== null)
  const mac = (useStore((s) => s.snap?.brand.platform) ?? platformName()) === "macos"
  // Mods is a developer page: without Developer mode it shows the library instead.
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  const chosen = useStore((s) => s.view)
  const view = chosen === "mods" && !developer ? "library" : chosen
  useSupportPrompt()
  useAutoplay()
  useForcedUpdate()
  useFriendsPolling()
  useInboxPolling()
  // A server on this PC is looked for when the window opens, so Servers shows it at once; Servers
  // keeps looking while it shows (local-server.ts).
  useEffect(() => void useLocalServer.getState().probe(), [])
  useEffect(() => {
    let off: (() => void) | undefined
    void onLauncherChange(scheduleRefresh).then(async (stop) => {
      off = stop
      // The launcher follows the system's language unless the player chose one.
      await setSystemLanguages([...navigator.languages]).catch(() => undefined)
      scheduleRefresh()
    })
    return () => off?.()
  }, [])
  return (
    <Direction.Provider dir={rtl ? "rtl" : "ltr"}>
      <TooltipProvider>
        {/* As in the portal: one bar across the top, the sidebar, the page and the friends list below it.
            On Builds the art is behind the whole window and the bar and both side panels are frosted
            glass over it (DESIGN.md › Window layout). --cover is the library's scroll (backdrop.tsx). */}
        <div id="app-shell" className="relative flex h-full flex-col bg-page [--cover:0]">
          {view === "library" && <AppBackdrop />}
          {/* The bar drags the window. WebView2 (Windows) moves it from the `drag` class; WebKitGTK and
              WKWebView ignore that, so Tauri drags from data-tauri-drag-region there. macOS draws its
              traffic lights over the bar's left end (tauri.macos.conf.json), so the logo starts after them. */}
          <header
            data-tauri-drag-region="deep"
            className={cn(
              "drag relative z-30 flex h-16 shrink-0 items-center border-b border-line bg-page/55 backdrop-blur-lg rtl:flex-row-reverse",
              mac ? "ps-[88px]" : "ps-4",
            )}
          >
            <Brand size="lg" />
            <div className="ms-auto flex items-center gap-4 pe-6 rtl:flex-row-reverse">
              <TopNav onArt={view === "library"} />
              {ready && <InboxButton onArt={view === "library"} className="-my-1" />}
              {ready && <FriendsButton onArt={view === "library"} className="-my-1 xl:hidden" />}
            </div>
            {!mac && (
              <div dir="ltr" className="self-start">
                <WindowControls />
              </div>
            )}
          </header>
          <div className="relative flex min-h-0 flex-1 rtl:flex-row-reverse">
            <Sidebar />
            <main className="relative min-w-0 flex-1 overflow-hidden">
              {view === "library" ? (
                ready ? <LibraryView /> : <LibrarySkeleton />
              ) : (
                <div className="h-full">{!ready ? null : view === "mods" ? <ModsView /> : view === "servers" ? <ServersView /> : <SettingsView />}</div>
              )}
              {ready && <OfflineStrip />}
            </main>
            {/* Wide windows: the friends list on the right, the sidebar's mirror (narrower ones open it from the nav). */}
            {ready && <FriendsRail />}
          </div>
        </div>
        <DialogHost />
        <ShareDialog />
        {ready && <ProfilePromptDialog />}
        {ready && <AssetsPromptDialog />}
        {ready && <ConnectLink />}
        {ready && <SwitchNotice />}
        {ready && <TelemetryNotice />}
        <Toaster
          position="bottom-right"
          theme="dark"
          containerAriaLabel={t("shell.notifications")}
          toastOptions={{ className: "!glass !rounded-lg !text-fg !border-line !text-[13px]" }}
        />
      </TooltipProvider>
    </Direction.Provider>
  )
}
