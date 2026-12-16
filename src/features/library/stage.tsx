// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ChevronDown } from "lucide-react"
import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { openLink } from "@/api/links"
import { LiquidLogo } from "@/components/brand/liquid-logo/liquid-logo"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"

/** How near the hero's bottom, in pixels, the pointer shows the hint toward the details. */
const NEAR_END_PX = 160
/** The window size, in CSS pixels, at which the library is drawn at full size; smaller windows scale it down. */
const FULL_SIZE_WIDTH = 1320
const FULL_SIZE_HEIGHT = 860
/** The smallest the library is scaled. */
const SMALLEST_UI = 0.72
/** How far, as a share of the window's height, the page scrolls while the hero shrinks. */
const SQUISH_SPAN = 0.8
/** How shrunk the hero is when it stops taking clicks and focus. */
const INERT_SQUISH = 0.45
/** Going down, the share of the way to the details past which the sheet snaps open. */
const OPEN_PULL = 0.12
/** Going up, the share of the way to the details under which the sheet snaps closed. */
const CLOSE_PUSH = 0.88
/** How long scrolling rests before the sheet snaps, in milliseconds. */
const SETTLE_MS = 140

/**
 * The page frame: the art fills the page and stays put, with the project's column over its left
 * side. Scrolling moves the column up with the details sheet below it, so both stay readable,
 * while the art dims behind them. A "Details" hint at the bottom says there is more, shown only once the
 * pointer comes near the bottom (or the hint has keyboard focus), so it doesn't sit over the art.
 */
export function Stage({ below, children }: { below?: React.ReactNode; children: React.ReactNode }) {
  const t = useT()
  // The pointer is near the bottom of the hero, heading for the details: only then the hint shows.
  const [nearEnd, setNearEnd] = useState(false)
  const onHeroPointer = (event: React.PointerEvent<HTMLElement>) =>
    setNearEnd(event.clientY > event.currentTarget.getBoundingClientRect().bottom - NEAR_END_PX)
  const column = useRef<HTMLDivElement>(null)
  // The sheet settles like a drawer: let go partway and it glides open (or shut, going back up).
  const settle = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const last = useRef({ top: 0, down: true })
  useEffect(() => () => clearTimeout(settle.current), [])
  // The hero column scales with the window (--ui, 0.72-1), so the art keeps most of a small window:
  // full size only from about 1320 x 860, a little over three quarters at the default size.
  const page = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const box = page.current
    if (!box) return
    const fit = () => {
      const uiScale = Math.min(1, Math.max(SMALLEST_UI, Math.min(box.clientWidth / FULL_SIZE_WIDTH, box.clientHeight / FULL_SIZE_HEIGHT)))
      box.style.setProperty("--ui", uiScale.toFixed(3))
    }
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(box)
    return () => watch.disconnect()
  }, [])
  // The art is the window's backdrop (components/shell/backdrop.tsx): leaving the page leaves it at rest.
  useEffect(() => () => document.getElementById("app-shell")?.style.setProperty("--cover", "0"), [])
  // Set straight from the scroll, not through React: 0 at rest, 1 a page down. On the shell, so the
  // window-wide art under the glass moves with the page.
  const onScroll = (event: React.UIEvent<HTMLDivElement>) => {
    const box = event.currentTarget
    const cover = String(Math.min(1, box.scrollTop / Math.max(1, box.clientHeight)))
    box.style.setProperty("--cover", cover)
    document.getElementById("app-shell")?.style.setProperty("--cover", cover)
    // The hero shrinks and fades as the page scrolls: the logo, summary and downloads line first, then the
    // whole column. Once it is mostly gone it takes no clicks or focus, so nothing unseen can be pressed.
    const squish = Math.min(1, box.scrollTop / Math.max(1, box.clientHeight * SQUISH_SPAN))
    box.style.setProperty("--squish", String(squish))
    if (column.current) column.current.inert = squish > INERT_SQUISH
    const top = box.scrollTop
    if (top !== last.current.top) last.current = { top, down: top > last.current.top }
    clearTimeout(settle.current)
    settle.current = setTimeout(() => {
      const sheet = document.getElementById("library-details")
      if (!sheet) return
      const open = sheet.offsetTop
      const now = box.scrollTop
      if (now <= 0 || now >= open - 1) return
      // A small pull opens it; going back up, a small push closes it.
      const opening = last.current.down ? now > open * OPEN_PULL : now > open * CLOSE_PUSH
      const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches
      box.scrollTo({ top: opening ? open : 0, behavior: still ? "auto" : "smooth" })
    }, SETTLE_MS)
  }
  return (
    <div
      ref={page}
      className="h-full overflow-x-hidden overflow-y-auto [--cover:0] [--squish:0] [--ui:0.8] [container-type:size] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      onScroll={onScroll}
    >
      {/* The art is behind the whole window (components/shell/backdrop.tsx), not in the page. */}
      <section
        className="relative flex min-h-[max(620px,100cqh)] flex-col justify-end"
        onPointerMove={below ? onHeroPointer : undefined}
        onPointerLeave={() => setNearEnd(false)}
      >
        <div
          ref={column}
          className="box-content mr-auto w-[min(calc(600px*var(--ui)),calc(100%-96px))] origin-bottom-left px-[56px] pt-[40px] opacity-[calc(1-var(--squish)*1.6)] [transform:scale(calc(1-var(--squish)*0.25))]"
          style={{ paddingBottom: below ? "calc(72px - var(--squish) * 40px)" : 48 }}
        >
          {/* zoom, not a transform: the smaller column also takes less room, so the art shows more. */}
          <div style={{ zoom: "var(--ui)" }}>{children}</div>
        </div>
        <CommunityLink />
        {below && (
          <div className="absolute bottom-[22px] left-1/2 -translate-x-1/2 opacity-[calc(1-var(--cover)*5)]">
            <button
              type="button"
              onClick={showDetails}
              className={cn(
                "flex cursor-pointer flex-col items-center gap-[2px] rounded-md px-3 py-1 text-[11px] leading-4 font-semibold tracking-[0.16em] text-white/55 uppercase transition-[opacity,color] duration-200 ease-out [text-shadow:0_1px_8px_rgb(20_10_35/0.6)] hover:text-white focus-visible:opacity-100",
                nearEnd ? "opacity-100" : "opacity-0",
              )}
            >
              {t("library.hero.details")}
              <ChevronDown aria-hidden className="size-4 animate-[hint-nudge_2.4s_ease-in-out_infinite] motion-reduce:animate-none" />
            </button>
          </div>
        )}
      </section>
      {below && (
        <div
          id="library-details"
          className="relative z-10 mx-[calc(max(0,1-var(--cover)*1.1)*14px)] min-h-[100cqh] rounded-t-[calc(max(0,1-var(--cover)*1.1)*24px)] border-t border-line bg-page px-4 pt-[18px] shadow-[0_-24px_60px_rgb(0_0_0/0.5)]"
        >
          {below}
        </div>
      )}
    </div>
  )
}

const FLUXER_INVITE = "https://fluxer.gg/28qlDRxj"

/**
 * The community server, in the hero's bottom-right corner: the glossy liquid logo. It pours in once
 * when the hero appears (a squashed droplet that springs out into the disc); pointing at it (or
 * tabbing to it) stirs the liquid, and the usual tooltip says where it goes.
 */
function CommunityLink() {
  const t = useT()
  // Always on show: it pours in once when the hero appears; hovering stirs the liquid.
  const [shown, setShown] = useState(false)
  const [stirred, setStirred] = useState(false)
  useEffect(() => {
    const id = requestAnimationFrame(() => setShown(true))
    return () => cancelAnimationFrame(id)
  }, [])
  return (
    <Tooltip label={t("library.hero.communityHint")} side="left">
      <a
        href={FLUXER_INVITE}
        aria-label={t("library.hero.community")}
        data-shown={shown}
        onClick={(event) => {
          event.preventDefault()
          openLink(FLUXER_INVITE)
        }}
        onPointerEnter={() => setStirred(true)}
        onPointerLeave={() => setStirred(false)}
        onFocus={() => setStirred(true)}
        onBlur={() => setStirred(false)}
        className="group absolute right-[36px] bottom-[36px] size-16 cursor-pointer rounded-full opacity-[calc(1-var(--squish,0)*2.2)] outline-none"
      >
        <span
          className={cn(
            // A dark drop shadow lifts it off the art; a faint pink bloom matches the lens's rim light.
            "absolute inset-0 rounded-full opacity-0 [scale:0.5] [filter:drop-shadow(0_8px_20px_rgb(16_19_63/0.7))_drop-shadow(0_0_10px_rgb(255_100_159/0.32))]",
            // Out: a quick drain. In: a springy pour that overshoots and settles.
            "[transition:scale_260ms_cubic-bezier(.5,0,.75,0),opacity_220ms_ease-in_40ms]",
            "group-data-[shown=true]:opacity-100 group-data-[shown=true]:[scale:1] group-data-[shown=true]:[transition:scale_560ms_cubic-bezier(.3,1.75,.45,1),opacity_160ms_ease-out]",
            "group-focus-visible:shadow-[0_0_0_2px_var(--color-focus)]",
            // Hovered: a little swell as the liquid stirs.
            "group-hover:group-data-[shown=true]:[scale:1.08]",
            // Reduced motion: no shape change, only a fade.
            "motion-reduce:[scale:1]! motion-reduce:[transition:opacity_200ms_ease-out]!",
          )}
        >
          {/* The droplet: flattened and lumpy at rest, springing round on its own beat so it wobbles. */}
          <span
            className={cn(
              "block size-full overflow-hidden [border-radius:44%_56%_62%_38%/58%_42%_58%_42%] [transform:scale(1.18,0.66)]",
              "[transition:transform_260ms_cubic-bezier(.5,0,.75,0),border-radius_260ms_ease-in]",
              "group-data-[shown=true]:[border-radius:50%] group-data-[shown=true]:[transform:none] group-data-[shown=true]:[transition:transform_680ms_cubic-bezier(.25,1.9,.4,1),border-radius_520ms_cubic-bezier(.3,1.4,.5,1)]",
              "motion-reduce:[border-radius:50%]! motion-reduce:[transform:none]!",
            )}
          >
            <LiquidLogo size={64} speed={2.4} stirred={stirred} finish="gloss" className="block" />
          </span>
        </span>
      </a>
    </Tooltip>
  )
}

function showDetails() {
  document.getElementById("library-details")?.scrollIntoView({ behavior: "smooth", block: "start" })
}
