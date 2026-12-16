// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { PawPrint } from "lucide-react"
import { useRef } from "react"
import { toast } from "sonner"
import { t } from "@/i18n"
import { cn } from "@/lib/utils"
import { pawsUnlocked, unlockPaws, useTheme } from "@/state/theme"

/** Clicks on the logo that unlock the hidden look. */
const UNLOCK_CLICKS = 7

/** The ROME VI mark (public/logo.png, the portal's, with room for its glow) and the name: "ROME VI" heavy, "Launcher" in pink script, as the portal sets "ROME VI Portal". */
export function Brand({ size = "md" }: { size?: "md" | "lg" }) {
  const large = size === "lg"
  const theme = useTheme()
  const clicks = useRef(0)
  // Seven clicks on the logo unlock a hidden look. Nothing else happens.
  const onLogo = () => {
    clicks.current += 1
    if (clicks.current < UNLOCK_CLICKS || pawsUnlocked()) return
    unlockPaws()
    toast.success(t("shell.unlocked"))
  }
  return (
    <div className={cn("flex items-center", large ? "gap-3 [-webkit-app-region:no-drag]" : "gap-2")} onClick={large ? onLogo : undefined}>
      <img
        src="/logo.png"
        alt=""
        onClick={onLogo}
        data-tauri-drag-region="false"
        className={cn("w-auto select-none [-webkit-app-region:no-drag]", large ? "h-9" : "h-6")}
        draggable={false}
      />
      <span className="flex items-baseline leading-none">
        <span className={cn("font-display font-extrabold tracking-[-0.02em] text-fg", large ? "text-[22px]" : "text-[16px]")}>ROME VI</span>
        {/* i18n-ignore: the name "ROME VI", in two styles */}
        <span className={cn("ml-1 font-script text-accent-fg", large ? "text-[26px]" : "text-[19px]")}>Launcher</span>
      </span>
      {theme === "paws" && <PawPrint aria-hidden className="ml-1 size-3.5 text-accent-fg" />}
    </div>
  )
}
