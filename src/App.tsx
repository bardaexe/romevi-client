import { useEffect } from "react"
import { Toaster } from "sonner"
import { OfflineStrip } from "@/components/shell/offline-strip"
import { Sidebar } from "@/components/shell/sidebar"
import { TopNav } from "@/components/shell/top-nav"
import { WindowControls } from "@/components/shell/window-controls"
import { TooltipProvider } from "@/components/ui/tooltip"
import { ShareDialog } from "@/features/bench/share-dialog"
import { useSharePrompt } from "@/features/bench/share-prompt"
import { useAutoplay } from "@/features/library/autoplay"
import { Dialogs } from "@/features/dialogs/dialogs"
import { useT } from "@/i18n"
import { LibrarySkeleton, LibraryView } from "@/features/library/library-view"
import { ModsView } from "@/features/library/mods-view"
import { SettingsView } from "@/features/settings/settings-view"
import { act, getBackend, platformName } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"

export function App() {
  const t = useT()
  // Only whether a snapshot came and the platform: the window's frame is not drawn again for every snapshot.
  const ready = useStore((s) => s.snap !== null)
  const mac = (useStore((s) => s.snap?.brand.platform) ?? platformName()) === "macos"
  const view = useStore((s) => s.view)
  useSharePrompt()
  useAutoplay()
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
    <TooltipProvider>
      <div className="flex h-full">
        <Sidebar />
        <main className="relative min-w-0 flex-1 overflow-hidden bg-page">
          {/* The top of the window drags it; the controls and the page nav sit over the art. WebView2
              (Windows) moves the window from the `drag` class; WebKitGTK and WKWebView ignore it, so
              Tauri drags from data-tauri-drag-region there. macOS draws its own traffic lights (top
              left, over the sidebar), so no buttons here. */}
          <div data-tauri-drag-region="deep" className="drag absolute inset-x-0 top-0 z-40 flex h-[28px] justify-end">
            {!mac && <WindowControls />}
          </div>
          <div data-tauri-drag-region="deep" className="drag absolute inset-x-0 top-[28px] z-30 flex h-[52px] items-center justify-end pr-[53px]">
            <TopNav onArt={view === "library"} />
          </div>
          {view === "library" ? (
            ready ? <LibraryView /> : <LibrarySkeleton />
          ) : (
            // Other pages scroll below the nav, not under it.
            <div className="h-full border-t-0 pt-[80px]">
              <div className="h-full border-t border-line">{!ready ? null : view === "mods" ? <ModsView /> : <SettingsView />}</div>
            </div>
          )}
          {ready && <OfflineStrip />}
        </main>
      </div>
      <Dialogs />
      <ShareDialog />
      <Toaster
        position="bottom-right"
        theme="dark"
        containerAriaLabel={t("shell.notifications")}
        toastOptions={{ className: "!glass !rounded-lg !text-fg !border-line !text-[13px]" }}
      />
    </TooltipProvider>
  )
}
