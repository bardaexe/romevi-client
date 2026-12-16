// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Plus } from "lucide-react"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { chooseCustomBuild } from "@/features/library/custom-build"

/** Developer mode's placeholder below Dev: a row-shaped button that picks a package folder as the custom build. */
export function AddCustomBuild({ collapsed }: { collapsed: boolean }) {
  const t = useT()
  const label = t("shell.list.addCustom")
  return (
    <Tooltip label={label} side="right" disabled={!collapsed}>
      <button
        type="button"
        data-row
        tabIndex={-1}
        dir={collapsed ? "ltr" : undefined}
        aria-label={collapsed ? label : undefined}
        onClick={() => void chooseCustomBuild(t("shell.list.pickCustom"))}
        className={cn(
          "group relative flex h-[52px] cursor-pointer items-center gap-[12px] pe-[20px] ps-(--edge) text-start outline-none",
          collapsed ? "w-(--rail)" : "w-full",
        )}
      >
        <span
          className={cn(
            "absolute inset-y-[4px] transition-[width,background-color] duration-[250ms] ease-out group-hover:bg-fill-1 motion-reduce:transition-none",
            "group-focus-visible:bg-fill-2 group-focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
            collapsed ? "left-[calc(var(--edge)-6px)] w-[44px] rounded-[14px]" : "start-[calc(var(--edge)-6px)] w-[calc(100%-var(--edge)-4px)] rounded-lg",
          )}
        />
        {/* Dashed, where a build's avatar would be: a place to fill rather than a build. */}
        <span className="relative grid size-[32px] shrink-0 place-items-center rounded-[7.7px] border border-dashed border-line-2 text-fg-3 transition-colors group-hover:border-fg-3 group-hover:text-fg-2">
          <Plus className="size-4" />
        </span>
        {!collapsed && (
          <span className="relative min-w-0 flex-1 animate-[fade-in_250ms_ease-out]">
            <span className="block truncate text-body font-medium text-fg-2 group-hover:text-fg">{label}</span>
            <span className="mt-[3px] block truncate text-[12px] leading-[16px] text-fg-4">{t("shell.list.addCustomLine")}</span>
          </span>
        )}
      </button>
    </Tooltip>
  )
}
