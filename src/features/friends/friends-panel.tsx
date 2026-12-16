// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Search, UserPlus, X } from "lucide-react"
import { useRef, useState } from "react"
import { toast } from "sonner"
import { friendsRemove, friendsRequest } from "@/api/friends"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { FriendPerson } from "@/lib/types"
import { cn } from "@/lib/utils"
import { useFriends } from "./friends-store"
import { FriendSections } from "./friend-sections"
import { iconButton, labelClass, SignIn } from "./friends-parts"

/*
 * The friends list, as the portal's (romevi-portal web/src/components/friends/friends-panel.tsx):
 * the rows are the sidebar's project row (avatar, name, a quiet line under it), one per friend.
 * The line is the server they play on, when they play on one; Join starts the game there. Friends
 * playing come first. Requests to the player sit on top; the ones they sent below.
 */

/** The friends list. In a sheet, `onClose` adds a close button beside the title. */
export function FriendsPanel({ className, onClose }: { className?: string; onClose?: () => void }) {
  const t = useT()
  const { data: all, signedIn, error, load } = useFriends()
  const [adding, setAdding] = useState(false)
  const [username, setUsername] = useState("")
  const [addError, setAddError] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const [busy, setBusy] = useState<string | null>(null)
  const [removing, setRemoving] = useState<FriendPerson | null>(null)
  const [query, setQuery] = useState("")
  const input = useRef<HTMLInputElement>(null)

  const add = async (name: string) => {
    setSending(true)
    try {
      const status = await friendsRequest(name)
      const who = name.replace(/^@/, "")
      toast.success(status === "friends" ? t("friends.nowFriends", { username: who }) : t("friends.sent", { username: who }))
      setUsername("")
      setAdding(false)
      void load()
    } catch (error) {
      setAddError(typeof error === "string" ? error : t("friends.failed"))
    } finally {
      setSending(false)
    }
  }
  /** Accept, decline, cancel or remove: `key` marks the button working meanwhile. */
  const act = async (key: string, work: () => Promise<void>) => {
    setBusy(key)
    try {
      await work()
      setRemoving(null)
      await load()
    } catch (error) {
      toast.error(typeof error === "string" ? error : t("friends.failed"))
    } finally {
      setBusy(null)
    }
  }

  const everyone = all ? all.friends.length + all.incoming.length + all.outgoing.length : 0

  return (
    <div className={cn("flex min-h-0 flex-col", className)}>
      <div className="flex min-h-[50px] shrink-0 items-center justify-between gap-1 ps-[22px] pe-[14px] pt-[18px]">
        <h2 className={labelClass}>{t("friends.title")}</h2>
        <span className="flex-1" />
        {signedIn && (
          <button
            className={cn(iconButton, "size-8 [&_svg]:size-4", adding && "bg-fill-2 text-fg")}
            aria-label={t("friends.add")}
            title={t("friends.add")}
            aria-expanded={adding}
            onClick={() => {
              setAdding((a) => !a)
              setAddError(null)
              requestAnimationFrame(() => input.current?.focus())
            }}
          >
            <UserPlus />
          </button>
        )}
        {onClose && (
          <button className={cn(iconButton, "size-8 [&_svg]:size-4")} aria-label={t("friends.close")} onClick={onClose}>
            <X />
          </button>
        )}
      </div>

      {signedIn === false ? (
        <SignIn />
      ) : (
        <>
          {everyone > 0 && (
            <div className="px-[14px] pt-3">
              <div className="relative">
                <Search className="pointer-events-none absolute start-2.5 top-1/2 size-3.5 -translate-y-1/2 text-fg-4" aria-hidden />
                <input
                  type="search"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Escape" && query) {
                      event.stopPropagation()
                      setQuery("")
                    }
                  }}
                  placeholder={t("friends.search")}
                  aria-label={t("friends.search")}
                  autoComplete="off"
                  spellCheck={false}
                  className="h-8 w-full rounded-md border border-transparent bg-fill-1 ps-8 pe-2.5 text-secondary text-fg transition-colors duration-150 placeholder:text-fg-4 hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:bg-fill-2 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none [&::-webkit-search-cancel-button]:hidden"
                />
              </div>
            </div>
          )}

          {adding && (
            <form
              className="px-[14px] pt-3"
              onSubmit={(event) => {
                event.preventDefault()
                const name = username.trim()
                if (name) void add(name)
              }}
            >
              <div className="flex items-center gap-1 rounded-md border border-line bg-fill-1 py-0.5 ps-2.5 pe-0.5 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
                <span className="text-body text-fg-4">@</span>
                <input
                  ref={input}
                  value={username}
                  onChange={(event) => {
                    setUsername(event.target.value)
                    setAddError(null)
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "Escape") setAdding(false)
                  }}
                  placeholder={t("friends.username")}
                  aria-label={t("friends.usernameLabel")}
                  aria-invalid={addError ? true : undefined}
                  maxLength={21}
                  autoComplete="off"
                  spellCheck={false}
                  className="h-8 min-w-0 flex-1 bg-transparent text-body text-fg placeholder:text-fg-4 focus:outline-none"
                />
                <button type="submit" className={cn(iconButton, "text-accent-fg")} disabled={!username.trim() || sending} aria-label={t("friends.send")}>
                  {sending ? <Spinner className="size-3.5" /> : <UserPlus />}
                </button>
              </div>
              <p className={cn("ps-0.5 pt-1.5 text-caption", addError ? "text-bad" : "text-fg-4")}>{addError ?? t("friends.usernameHint")}</p>
            </form>
          )}

          <div className="min-h-0 flex-1 overflow-y-auto pb-4">
            <FriendSections all={all} error={error} query={query} busy={busy} act={act} onRemove={setRemoving} />
          </div>
        </>
      )}

      <Dialog
        open={removing !== null}
        onOpenChange={(o) => !o && setRemoving(null)}
        title={t("friends.removeTitle", { name: removing?.nickname ?? "" })}
        description={t("friends.removeBody")}
        footer={
          <>
            <Button
              variant="danger-solid"
              disabled={busy !== null}
              onClick={() => removing && void act(`remove-${removing.id}`, () => friendsRemove(removing.id))}
            >
              {busy !== null && <Spinner className="size-3.5 text-white" />}
              {t("friends.remove")}
            </Button>
            <Button variant="ghost" onClick={() => setRemoving(null)}>
              {t("common.cancel")}
            </Button>
          </>
        }
      />
    </div>
  )
}
