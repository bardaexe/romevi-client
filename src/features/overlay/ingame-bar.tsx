// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useState } from "react"
import type * as React from "react"
import { inTauri } from "@/api/backend"
import { barDo, barInfo } from "@/api/ingame-bar"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import type { BarInfo } from "@/lib/types"
import { playedFor } from "./bar"

/** How often the bar asks the launcher what to show; the time played moves with it. */
const POLL_MS = 1000

/**
 * The in-game bar, in its own small window at the top of the game's screen (src-tauri/src/
 * ingame_bar.rs): the build's name and version, how long it has run, Show launcher and Stop, on
 * one dark translucent strip. The window never takes the keyboard from the game; Ctrl+Shift+H
 * hides it. In the browser mock, ?view=ingame-bar shows it over a stand-in for the game.
 */
export function IngameBar() {
  const t = useT()
  const [info, setInfo] = useState<BarInfo | null>(null)
  const [now, setNow] = useState(() => Date.now())
  const [asked, setAsked] = useState(false)

  useEffect(() => {
    let live = true
    const tick = () => {
      barInfo()
        .then((next) => {
          if (!live) return
          setInfo(next)
          setNow(Date.now())
        })
        .catch(() => undefined)
    }
    tick()
    const timer = setInterval(tick, POLL_MS)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [])

  const strip = info && <Strip info={info} now={now} stopping={info.stopping || asked} onStop={() => {
    setAsked(true)
    barDo("stop").catch(() => setAsked(false))
  }} t={t} />

  if (inTauri) return strip
  // The browser mock: a dark stand-in for the game behind the 520 × 40 window.
  return (
    <div className="grid h-full place-items-start justify-center bg-[#2b2e35] pt-3">
      <div className="h-10 w-[520px]">{strip}</div>
    </div>
  )
}

function Strip({ info, now, stopping, onStop, t }: { info: BarInfo; now: number; stopping: boolean; onStop(): void; t: ReturnType<typeof useT> }) {
  const played = playedFor(info.started_at, now)
  const time =
    played.kind === "justStarted"
      ? t("overlay.bar.justStarted")
      : played.kind === "minutes"
        ? t("overlay.bar.minutes", { minutes: played.minutes })
        : t("overlay.bar.hours", { hours: played.hours, minutes: played.minutes })
  return (
    <div
      role="toolbar"
      aria-label={t("overlay.bar.label")}
      title={info.hotkey ? t("overlay.bar.hint") : t("overlay.bar.hintNoKey")}
      className="flex h-10 w-full items-center gap-3 rounded-lg border border-white/[0.08] bg-[rgb(10_9_14/0.86)] pr-1.5 pl-3.5 text-white"
    >
      <div className="flex min-w-0 items-baseline gap-2">
        <span className="truncate font-display text-[13px] leading-[18px] font-semibold">{info.name}</span>
        {info.build && (
          <span dir="ltr" className="shrink-0 font-mono text-[11.5px] leading-[16px] text-white/45">
            {info.build}
          </span>
        )}
      </div>
      <span aria-hidden className="h-4 w-px shrink-0 bg-white/15" />
      <span className="shrink-0 text-[12px] leading-[16px] text-white/65 tabular-nums">{stopping ? t("overlay.bar.stopping") : time}</span>
      <div className="ml-auto flex shrink-0 items-center">
        <BarButton onClick={() => void barDo("launcher").catch(() => undefined)}>{t("overlay.bar.showLauncher")}</BarButton>
        <BarButton disabled={stopping} onClick={onStop}>
          {t("overlay.bar.stop")}
        </BarButton>
      </div>
    </div>
  )
}

function BarButton({ className, ...props }: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      className={cn(
        "h-7 rounded-md px-2.5 text-[12px] leading-[16px] font-medium text-white/70 transition-colors duration-150 hover:bg-white/10 hover:text-white focus-visible:outline-2 focus-visible:outline-white/50 disabled:pointer-events-none disabled:opacity-40",
        className,
      )}
      {...props}
    />
  )
}
