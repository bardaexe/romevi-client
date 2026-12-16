// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { cn } from "@/lib/utils"

/** A placeholder bar with a slow sheen; it stays still for reduced-motion users. */
export function Bone({ className, style }: { className?: string; style?: React.CSSProperties }) {
  return (
    <span
      aria-hidden
      style={style}
      className={cn(
        "block rounded-sm bg-fill-2 bg-[linear-gradient(90deg,transparent_30%,rgb(255_255_255/0.05)_50%,transparent_70%)] bg-size-[200%_100%] animate-[busy_1.8s_ease-in-out_infinite] motion-reduce:animate-none",
        className,
      )}
    />
  )
}
