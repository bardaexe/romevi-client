// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useRef, useState } from "react"
import { openLink } from "@/api/links"
import { onLauncherChange } from "@/api/snapshot"
import { checkUpdate, leaveUpdate, restartToUpdate, updateNow } from "@/api/updater"
import { Button } from "@/components/ui/button"
import { formatBytes, formatNumber, useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { scheduleRefresh } from "@/state/refresh"
import { useStore } from "@/state/store"
import { phaseOf, shareOf, shouldDownload, shouldRestart, troubleOf, type Phase } from "./screen"

/** A whole, in %. */
const PERCENT = 100

/** How long "Installing update…" shows on the full bar before the launcher swaps itself and restarts. */
const FULL_BEAT_MS = 900

/**
 * The update screen, in its own small borderless window while the launcher's is hidden (src-tauri/
 * src/update_screen.rs): the ROME VI mark and name, one line saying what happens, and a thin bar
 * with the download's real bytes, kept together in the middle over a faint Vice City texture. When the download is in, it installs and restarts on its own.
 * The update is required (features/shared/forced-update.ts): there is no Not now. A failure says
 * why, with Try again and the website's Downloads page, where the new launcher can be fetched.
 */
export function UpdateScreen() {
  const t = useT()
  const updater = useStore((s) => s.snap?.updater)
  const [restarting, setRestarting] = useState(false)
  // A refusal or failure of an action the screen asked for; it holds until Try again.
  const [problem, setProblem] = useState<string | null>(null)
  const asked = useRef(false)
  const trouble = troubleOf(updater, problem)
  const phase = phaseOf(updater, restarting, trouble)
  const download = shouldDownload(updater, asked.current, trouble)
  const restart = shouldRestart(updater, restarting, trouble)

  useEffect(() => {
    let off: (() => void) | undefined
    void onLauncherChange(scheduleRefresh).then((stop) => {
      off = stop
      scheduleRefresh()
    })
    return () => off?.()
  }, [])

  // An update found again after Try again downloads straight away.
  useEffect(() => {
    if (!download || asked.current) return
    asked.current = true
    updateNow().catch((error) => setProblem(String(error)))
  }, [download])

  // Downloaded: a beat on the full bar, then the launcher swaps itself for the new version.
  useEffect(() => {
    if (!restart) return
    const timer = setTimeout(() => {
      setRestarting(true)
      restartToUpdate().catch((error) => {
        setProblem(String(error))
        setRestarting(false)
      })
    }, FULL_BEAT_MS)
    return () => clearTimeout(timer)
  }, [restart])

  const retry = () => {
    asked.current = false
    setProblem(null)
    // A refused download or restart is asked for again by the effects above; anything else
    // checks again, and an update found downloads.
    if (updater?.state === "available" || updater?.state === "downloaded" || updater?.state === "downloading") return
    checkUpdate().catch((error) => setProblem(String(error)))
  }

  const detail = !trouble ? null : "text" in trouble ? trouble.text : trouble.key === "current" ? t("settings.updates.current") : null
  const share = shareOf(updater)
  const line = LINE[phase]

  const error = phase === "error"

  return (
    <div
      data-tauri-drag-region
      className="drag relative grid h-full place-items-center overflow-hidden bg-ground px-6 text-white select-none"
    >
      <Pattern />

      {/* One group, centred at any window size: mark, name, the line, then the bar or the way out. */}
      <div className="pointer-events-none relative flex w-full max-w-[340px] flex-col items-center animate-[fade-in_400ms_ease-out]">
        <img
          src="/logo.png"
          alt=""
          draggable={false}
          className="h-16 w-auto"
        />
        <span dir="ltr" className="mt-3 flex h-7 items-baseline leading-none" aria-label="ROME VI">
          <span className="font-display text-[21px] font-extrabold tracking-[-0.02em] text-[#fff3f6]">ROME VI</span>
          {/* i18n-ignore: the name "ROME VI", in two styles */}
          <span className="ml-1 font-script text-[26px] text-[#ff8cc4]">Launcher</span>
        </span>

        <p
          role="status"
          aria-live="polite"
          className={cn("text-[13px] leading-[18px] font-medium tracking-[0.01em] text-white/78", error ? "mt-5" : "mt-7")}
        >
          {error ? t("shell.update.unfinished") : t(line)}
        </p>
        {error ? (
          <div className="pointer-events-auto no-drag mt-1.5 flex flex-col items-center text-center">
            {detail && <p className="line-clamp-2 max-w-[340px] text-[12px] leading-4 text-white/45">{detail}</p>}
            <div className="mt-3.5 flex gap-2">
              <Button size="sm" variant="primary" onClick={retry}>{t("common.retry")}</Button>
              {updater?.releases && <Button size="sm" variant="ghost" onClick={() => openLink(updater.releases)}>{t("shell.update.page")}</Button>}
            </div>
          </div>
        ) : (
          <>
            <Bar share={share} got={updater?.got ?? 0} total={updater?.total ?? 0} phase={phase} />
            {phase === "downloading" && updater?.waits && (
              // The download goes on by itself, in the launcher's window too: the game starts without a connection.
              <div className="pointer-events-auto no-drag mt-2 flex flex-col items-center text-center">
                <p className="max-w-[340px] text-[12px] leading-4 text-white/45">{updater.waits}</p>
                <Button size="sm" variant="ghost" className="mt-2" onClick={() => void leaveUpdate()}>{t("shell.update.meanwhile")}</Button>
              </div>
            )}
          </>
        )}
      </div>
    </div>
  )
}

/**
 * The texture behind it all: small line drawings of Vice City (public/patterns/vice.svg) at a few
 * per cent, clear behind the mark and showing toward the edges, drifting slowly on the diagonal.
 * Reduced motion keeps it still.
 */
function Pattern() {
  return (
    <div
      aria-hidden
      className="pointer-events-none absolute inset-0 overflow-hidden opacity-[0.075] [mask-image:radial-gradient(ellipse_at_center,transparent_22%,rgb(0_0_0/0.55)_55%,black_85%)]"
    >
      <div className="absolute -inset-[240px] bg-[url(/patterns/vice.svg)] bg-[length:240px_240px] animate-[vice-drift_120s_linear_infinite] motion-reduce:animate-none" />
    </div>
  )
}

const LINE = {
  error: "shell.update.unfinished",
  preparing: "shell.update.preparing",
  downloading: "shell.update.fetching",
  installing: "shell.update.installing",
  restarting: "shell.update.restarting",
} as const satisfies Record<Phase, string>

/**
 * The thin bar under the line: filled by the real bytes once the size is known, a soft shimmer
 * before that and while it installs. Reduced motion keeps the shimmer still.
 */
function Bar({ share, got, total, phase }: { share: number | null; got: number; total: number; phase: Phase }) {
  const t = useT()
  const busy = share === null || phase === "installing" || phase === "restarting"
  const percent = share === null ? null : Math.floor(share * PERCENT)
  return (
    <div className="pointer-events-none mt-2.5 w-full max-w-[280px]">
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent ?? undefined}
        className="relative h-[3px] w-full overflow-hidden rounded-full bg-white/10"
      >
        {share !== null && (
          <div
            className="absolute inset-y-0 start-0 rounded-full bg-[#e0338a] transition-[width] duration-300 ease-out"
            style={{ width: `${share * 100}%` }}
          />
        )}
        {busy && (
          <div
            className={cn(
              "absolute inset-0 bg-[length:45%_100%] bg-no-repeat animate-[busy_1.6s_linear_infinite] motion-reduce:animate-none motion-reduce:bg-[length:100%_100%]",
              share === null
                ? "bg-[linear-gradient(90deg,transparent,#e0338a,transparent)] motion-reduce:opacity-50"
                : "bg-[linear-gradient(90deg,transparent,rgb(255_255_255/0.55),transparent)] motion-reduce:opacity-0",
            )}
          />
        )}
      </div>
      {/* The numbers keep their row, so the line above never jumps when they appear. */}
      <div className="mt-2 flex h-4 justify-between text-[11px] tabular-nums text-white/42">
        {phase === "downloading" && percent !== null && (
          <>
            <span>{formatNumber(percent / PERCENT, { style: "percent", maximumFractionDigits: 0 })}</span>
            <span>{t("shell.update.progress", { got: formatBytes(got), total: formatBytes(total) })}</span>
          </>
        )}
      </div>
    </div>
  )
}
