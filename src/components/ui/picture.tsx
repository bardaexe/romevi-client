// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState, type ImgHTMLAttributes, type ReactNode } from "react"
import { countryName, flagUrl } from "@/lib/regions"
import { cn } from "@/lib/utils"

/*
 * Pictures from the ROME VI portal, drawn as the portal draws them (romevi-portal
 * web/src/components/ui/picture.tsx, country.tsx, avatar.tsx, badge.tsx): a server's banner and
 * icon, a country's flag, a person's avatar, the live dot.
 */

/**
 * A large picture (a server's banner) that fades in once it has loaded, so it never paints in
 * strips. One already in the cache shows at once. Nothing is shown, and nothing is left behind,
 * if it fails.
 */
export function Picture({ className, onLoad, onError, ...props }: ImgHTMLAttributes<HTMLImageElement>) {
  const [state, setState] = useState<"loading" | "shown" | "failed">("loading")
  if (state === "failed") return null
  return (
    <img
      alt=""
      decoding="async"
      draggable={false}
      {...props}
      ref={(img) => {
        if (img?.complete && img.naturalWidth > 0 && state === "loading") setState("shown")
      }}
      onLoad={(event) => {
        setState("shown")
        onLoad?.(event)
      }}
      onError={(event) => {
        setState("failed")
        onError?.(event)
      }}
      className={cn("transition-opacity duration-300 ease-out motion-reduce:transition-none", state === "shown" ? "opacity-100" : "opacity-0", className)}
    />
  )
}

const ICON_SIZES = {
  /** Inline, beside text (a friend's server). */
  xs: "size-3.5 rounded-[3px] text-[8px]",
  /** A row of the server list. */
  md: "size-10 rounded-lg text-body",
  /** The server's page. */
  xl: "size-20 rounded-xl text-[28px] @lg:size-24",
} as const

/** A server's icon, or its initial on a tile. Lazy: only the rows on screen load theirs. */
export function ServerIcon({ name, url, size = "md", className }: { name: string; url: string | null; size?: keyof typeof ICON_SIZES; className?: string }) {
  const [broken, setBroken] = useState<string | null>(null)
  const shown = url && broken !== url
  return (
    <span
      className={cn(
        "grid shrink-0 place-items-center overflow-hidden bg-fill-3 font-display font-bold text-fg-2 outline -outline-offset-1 outline-white/8",
        ICON_SIZES[size],
        className,
      )}
    >
      {shown ? (
        <img src={url} alt="" width={96} height={96} loading="lazy" decoding="async" draggable={false} className="size-full object-cover" onError={() => setBroken(url)} />
      ) : (
        <span aria-hidden>{(name.trim()[0] ?? "?").toUpperCase()}</span>
      )}
    </span>
  )
}

/**
 * A server's country: its flag, then its name (`nameless`: the flag alone, the name in its
 * tooltip and for screen readers). Nothing at all for a server that names no country.
 */
export function Country({ code, className, nameless }: { code: string; className?: string; nameless?: boolean }) {
  const name = countryName(code)
  if (!name) return null
  const flag = flagUrl(code)
  return (
    <span className={cn("inline-flex min-w-0 items-center gap-1.5", className)} title={nameless ? name : undefined}>
      {flag && (
        <img
          src={flag}
          alt=""
          width={16}
          height={11}
          loading="lazy"
          decoding="async"
          draggable={false}
          className="h-[11px] w-4 shrink-0 rounded-[2px] object-cover outline -outline-offset-1 outline-white/12"
        />
      )}
      {nameless ? <span className="sr-only">{name}</span> : <span className="truncate">{name}</span>}
    </span>
  )
}

/** Online (green) or not (grey). */
export function LiveDot({ live }: { live: boolean }) {
  return <span aria-hidden className={cn("inline-block size-2 shrink-0 rounded-full", live ? "bg-ok" : "bg-fg-4")} />
}

/** A person's profile picture, or their initial on a tile when they have none. */
/** Everyone without a picture of their own, as on the portal (public/default-avatar.jpg). */
const DEFAULT_AVATAR = "/default-avatar.jpg"

/**
 * A person's profile picture, or the ROME VI default when they have none, as the portal draws it
 * (romevi-portal web/src/components/ui/avatar.tsx). Their initial only if even the default fails.
 */
export function Avatar({ name, url, className }: { name: string; url: string | null; className?: string }) {
  const [broken, setBroken] = useState<string | null>(null)
  const shown = url && broken !== url ? url : DEFAULT_AVATAR
  return (
    <span className={cn("grid size-8 shrink-0 place-items-center overflow-hidden rounded-md bg-fill-3 font-display text-body font-bold text-fg", className)}>
      {broken === DEFAULT_AVATAR ? (
        <span aria-hidden>{(name.trim()[0] ?? "?").toUpperCase()}</span>
      ) : (
        <img src={shown} alt="" width={64} height={64} loading="lazy" decoding="async" draggable={false} className="size-full object-cover" onError={() => setBroken(shown)} />
      )}
    </span>
  )
}

/** A small outlined tag (a server's tag on its page): a rectangle with a 1 px border, never a pill. */
export function Badge({ children }: { children: ReactNode }) {
  return <span className="inline-flex h-5 items-center gap-1.5 rounded-[4px] border border-line-2 px-1.5 text-[11px] leading-none font-semibold whitespace-nowrap text-fg-3">{children}</span>
}

/** A card as in the portal: hairline, faint fill, no shadow. */
export function Card({ className, children }: { className?: string; children: ReactNode }) {
  return <div className={cn("rounded-lg border border-line bg-fill-1", className)}>{children}</div>
}
