// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { t } from "@/i18n"
import type { Account, Action, AgentEventsView, BenchSent, Friends, LinkProbe, LocalServer, LogView, ProfileAnswer, ServerPage, Snapshot } from "./types"

/**
 * The system this runs on, from the browser or webview's own description. The
 * snapshot's `brand.platform` is the launcher's answer; this covers the first
 * paint and the browser mock.
 */
export function platformName(): "windows" | "macos" | "other" {
  const ua = typeof navigator === "undefined" ? "" : navigator.userAgent
  if (/Macintosh|Mac OS X/i.test(ua)) return "macos"
  if (/Windows/i.test(ua)) return "windows"
  return "other"
}

/** True inside the Tauri window; false in a plain browser (development, with a mock launcher). */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window

/**
 * The window's own glass and appearance, as the theme asks (main.rs window_look): light or dark,
 * glass on or off, and the tint Acrylic takes on Windows 10. Nothing in a browser.
 */
export async function setWindowLook(dark: boolean, glass: boolean, tint: [number, number, number]) {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("window_look", { dark, glass, tint }).catch(() => undefined)
}

interface Backend {
  snapshot(): Promise<Snapshot>
  act(action: Action): Promise<unknown>
  log(from: number, repo?: string): Promise<LogView>
  onChange(listener: () => void): Promise<() => void>
}

const tauriBackend: Backend = {
  async snapshot() {
    const { invoke } = await import("@tauri-apps/api/core")
    return invoke<Snapshot>("snapshot")
  },
  async act(action) {
    const { invoke } = await import("@tauri-apps/api/core")
    return invoke("act", { action })
  },
  async log(from, repo) {
    const { invoke } = await import("@tauri-apps/api/core")
    return invoke<LogView>("log", { from, repo })
  },
  async onChange(listener) {
    const { listen } = await import("@tauri-apps/api/event")
    return listen("launcher://changed", () => listener())
  },
}

let backend: Promise<Backend> | null = null

export function getBackend(): Promise<Backend> {
  if (!backend) {
    backend = inTauri ? Promise.resolve(tauriBackend) : import("@/dev/mock").then((m) => m.mockBackend)
  }
  return backend
}

/** What a link in Add a build is: a Git repository, or the files it offers (download.rs). */
export async function probeLink(link: string): Promise<LinkProbe> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.probeLink(link)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<LinkProbe>("probe_link", { link })
}

/** The agent runner's events from number `from` on (main.rs agent_events), as `log` gives a job's lines. */
export async function agentEvents(from: number): Promise<AgentEventsView> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.agentEvents(from)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<AgentEventsView>("agent_events", { from })
}

/** The server the last romevi://connect link named, once (links.rs take_link); null when none. */
export async function takeLink(): Promise<string | null> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.takeLink()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<string | null>("take_link")
}

/** Calls `listener` when a romevi:// link arrives (links.rs EVENT); returns the way to stop. */
export async function onLink(listener: () => void): Promise<() => void> {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen("launcher://link", () => listener())
}

/** A page of the portal's public server list (main.rs public_servers); errors are sentences. */
export async function publicServers(query: string, offset = 0): Promise<ServerPage> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.publicServers(query, offset)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<ServerPage>("public_servers", { query, offset })
}

/** The ROME VI server running on this PC (main.rs local_server), or null: a quick look, off the window's thread. */
export async function localServer(): Promise<LocalServer | null> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.localServer()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<LocalServer | null>("local_server")
}

/** The player's friends on the portal (main.rs friends_list); null when signed out. Errors are sentences. */
export async function friendsList(): Promise<Friends | null> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.friendsList()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<Friends | null>("friends_list")
}

/** Asks a player to be friends by username: "requested", or "friends" when they had asked first. */
export async function friendsRequest(username: string): Promise<"requested" | "friends"> {
  if (!inTauri) return (await (await import("@/dev/mock")).mockBackend.friendsRequest(username)) as "requested" | "friends"
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<"requested" | "friends">("friends_request", { username })
}

export async function friendsAccept(id: string): Promise<void> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.friendsAccept(id)
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("friends_accept", { id })
}

/** Removes a friend, declines their request or cancels the player's own. */
export async function friendsRemove(id: string): Promise<void> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.friendsRemove(id)
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("friends_remove", { id })
}

/** The signed-in ROME VI account, refreshed from the portal (main.rs account_status); null when signed out. */
export async function accountStatus(): Promise<Account | null> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.accountStatus()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<Account | null>("account_status")
}

/** Signs in through the browser; resolves once the player approved there (main.rs account_sign_in). */
export async function accountSignIn(): Promise<Account> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.accountSignIn()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<Account>("account_sign_in")
}

export async function accountSignOut(): Promise<void> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.accountSignOut()
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("account_sign_out")
}

/** The player's answer to a server's profile prompt (main.rs profile_answer): it goes to the portal, and the game's prompt closes. Errors are sentences. */
export async function profileAnswer(answer: ProfileAnswer): Promise<void> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.profileAnswer(answer)
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("profile_answer", { answer })
}

/** Shares a benchmark payload exactly as shown (main.rs bench_send); errors are sentences. */
export async function benchSend(payload: string): Promise<BenchSent> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.benchSend(payload)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<BenchSent>("bench_send", { payload })
}

export async function act<T = unknown>(action: Action): Promise<T> {
  return (await getBackend()).act(action) as Promise<T>
}

/** A file or folder picker (the system's own dialog); null when cancelled. */
export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri) return null
  const { open } = await import("@tauri-apps/plugin-dialog")
  const picked = await open({ directory: true, title })
  return typeof picked === "string" ? picked : null
}

export async function pickFile(title: string, filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  if (!inTauri) return null
  const { open } = await import("@tauri-apps/plugin-dialog")
  const picked = await open({ title, filters, multiple: false })
  return typeof picked === "string" ? picked : null
}

export async function saveFile(title: string, defaultPath: string, filters: { name: string; extensions: string[] }[]) {
  if (!inTauri) return null
  const { save } = await import("@tauri-apps/plugin-dialog")
  return save({ title, defaultPath, filters })
}

/**
 * Copies text: the clipboard plugin, then the browser's clipboard, then a hidden text field.
 * Throws only when every route fails, so the caller can say so.
 */
export async function copyText(text: string) {
  if (inTauri) {
    try {
      const { writeText } = await import("@tauri-apps/plugin-clipboard-manager")
      await writeText(text)
      return
    } catch {
      // Try the next route.
    }
  }
  try {
    await navigator.clipboard.writeText(text)
    return
  } catch {
    // Try the next route.
  }
  const field = document.createElement("textarea")
  field.value = text
  field.setAttribute("readonly", "")
  field.style.position = "fixed"
  field.style.opacity = "0"
  document.body.appendChild(field)
  field.select()
  const copied = document.execCommand("copy")
  field.remove()
  if (!copied) throw new Error(t("common.errors.copyFailed"))
}

/**
 * Opens a web link in the player's browser through the launcher (launcher/actions.rs `open_link`:
 * https links only, the system's own way of opening one). The opener plugin is not asked: its
 * permission has no URL scope, so it refused every link and each click went the long way round.
 * Throws when the link could not be opened, so the caller can say so (`openLink` does).
 */
export async function openUrl(url: string) {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core")
    await invoke("act", { action: { type: "open_link", url } })
    return
  }
  window.open(url, "_blank", "noopener")
}

/** Opens a web link and tells the player when it could not be opened (a toast), never silently. */
export function openLink(url: string) {
  openUrl(url).catch((error) => {
    void import("sonner").then(({ toast }) => toast.error(String(error)))
  })
}

/** A local picture as the window can load it. */
export async function fileSrc(path: string) {
  if (!inTauri) return path
  const { convertFileSrc } = await import("@tauri-apps/api/core")
  return convertFileSrc(path)
}
