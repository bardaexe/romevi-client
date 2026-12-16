// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { refreshProjects } from "@/api/library"
import { Bone } from "@/components/shell/skeleton"
import { useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { BIG, BIG_PRIMARY, DOT } from "./controls-style"

export function ListError({ error }: { error: string | null }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  return (
    <>
      <h1 className="mt-[22px] font-display text-[28px] leading-[34px] font-bold tracking-[-0.02em] text-white">{t("library.listError.title")}</h1>
      <div className="mt-[20px]">
        <button type="button" onClick={() => void run(refreshProjects())} className={cn(BIG, BIG_PRIMARY)}>
          {t("common.retry")}
        </button>
      </div>
      <p className="mt-[18px] text-[12px] leading-[15px] font-semibold tracking-[0.16em] text-white/65 uppercase">{t("library.listError.source")}</p>
      <p className="mt-[7px] flex items-start gap-[9px] text-[14px] leading-[18px] font-bold text-white">
        <span className={cn("mt-[5.5px] size-[7px] shrink-0 rounded-full", DOT.red)} aria-hidden />
        <span role="alert">{t("library.listError.body")}</span>
      </p>
      {!screenshot && error && (
        <p className="mt-2 text-[12px] leading-4 text-white/65" data-selectable>
          {error}
        </p>
      )}
    </>
  )
}

export function ControlsSkeleton() {
  const t = useT()
  return (
    <div aria-busy="true" aria-label={t("library.loading")}>
      <div className="mt-[24px] flex items-center gap-[14px]">
        <Bone className="size-12 rounded-[12px]" />
        <Bone className="h-9 w-[240px] rounded-md" />
      </div>
      <Bone className="mt-[14px] h-[14px] w-[480px] max-w-full" />
      <Bone className="mt-[8px] h-[14px] w-[320px]" />
      <div className="mt-[24px] flex gap-[12px]">
        <Bone className="h-[54px] w-[220px] rounded-lg" />
        <Bone className="size-[54px] rounded-lg" />
      </div>
      <Bone className="mt-[16px] h-[14px] w-[280px]" />
      <div className="mt-[28px] flex gap-[22px]">
        {[64, 52, 56].map((w) => (
          <div key={w} className="space-y-2">
            <Bone className="h-5" style={{ width: w }} />
            <Bone className="h-3 w-14" />
          </div>
        ))}
      </div>
      <Bone className="mt-[22px] h-[14px] w-[360px]" />
    </div>
  )
}
