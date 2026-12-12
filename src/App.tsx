import { ServersView } from "@/features/servers/servers-view"
import { ConnectLink } from "@/features/servers/connect-link"
import { FriendsButton, FriendsRail } from "@/features/friends/friends-rail"
import { useFriendsPolling } from "@/features/friends/friends-store"
import { useEffect } from "react"
import { Direction } from "radix-ui"
import { Toaster } from "sonner"
import { OfflineStrip } from "@/components/shell/offline-strip"
import { Sidebar } from "@/components/shell/sidebar"
import { TopNav } from "@/components/shell/top-nav"
import { WindowControls } from "@/components/shell/window-controls"
import { TooltipProvider } from "@/components/ui/tooltip"
import { ShareDialog } from "@/features/bench/share-dialog"
import { useSharePrompt } from "@/features/bench/share-prompt"
import { useSupportPrompt } from "@/features/shared/support-prompt"
import { useAutoplay } from "@/features/library/autoplay"
import { useForcedUpdate } from "@/features/shared/forced-update"
import { Dialogs } from "@/features/dialogs/dialogs"
import { isRtl, useLocale, useT } from "@/i18n"
import { LibrarySkeleton, LibraryView } from "@/features/library/library-view"
import { ModsView } from "@/features/library/mods-view"
import { SettingsView } from "@/features/settings/settings-view"
import { act, getBackend, platformName } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"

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
  useSharePrompt()
  useSupportPrompt()
  useAutoplay()
  useForcedUpdate()
  useFriendsPolling()
  useEffect(() => {
    let off: (() => void) | undefined
    void getBackend().then(async (b) => {
      off = await b.onChange(scheduleRefresh)
      // The launcher follows the system's language unless the player chose one.
      await act({ type: "set_system_languages", languages: [...navigator.languages] }).catch(() => undefined)
      scheduleRefresh()
    })
    return () => off?.()
  }, [])
  return (
    <Direction.Provider dir={rtl ? "rtl" : "ltr"}>
      <TooltipProvider>
        <div className="flex h-full rtl:flex-row-reverse">
          <Sidebar />
          <main className="relative flex min-w-0 flex-1 overflow-hidden bg-page rtl:flex-row-reverse">
            <div className="relative min-w-0 flex-1 overflow-hidden">
              <div data-tauri-drag-region="deep" className="drag absolute inset-x-0 top-[28px] z-30 flex h-[52px] items-center gap-4 pr-[53px] ltr:justify-end rtl:justify-start">
                <TopNav onArt={view === "library"} />
                {ready && <FriendsButton onArt={view === "library"} className="-my-1 xl:hidden" />}
              </div>
              {view === "library" ? (
                ready ? <LibraryView /> : <LibrarySkeleton />
              ) : (
                // Other pages scroll below the nav, not under it.
                <div className="h-full border-t-0 pt-[80px]">
                  <div className="h-full border-t border-line">{!ready ? null : view === "mods" ? <ModsView /> : view === "servers" ? <ServersView /> : <SettingsView />}</div>
                </div>
              )}
              {ready && <OfflineStrip />}
            </div>
            {/* Wide windows: the friends list on the right, the sidebar's mirror (narrower ones open it from the nav). */}
            {ready && <FriendsRail />}
            {/* The top of the window drags it; the controls and the page nav sit over the art. WebView2
                (Windows) moves the window from the `drag` class; WebKitGTK and WKWebView ignore it, so
                Tauri drags from data-tauri-drag-region there. macOS draws its own traffic lights (top
                left, over the sidebar), so no buttons here. */}
            <div data-tauri-drag-region="deep" className="drag absolute inset-x-0 top-0 z-40 flex h-[28px] ltr:justify-end rtl:justify-start">
              {!mac && <div dir="ltr"><WindowControls /></div>}
            </div>
          </main>
        </div>
        <Dialogs />
        <ShareDialog />
        {ready && <ConnectLink />}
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
