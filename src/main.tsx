// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { App } from "./App"
import { LauncherSocial } from "./features/social/host"
import { IngameBar } from "./features/overlay/ingame-bar"
import { UpdateScreen } from "./features/updater/update-screen"
import { inTauri } from "./api/backend"
import { platformName } from "./api/window"
import "./fonts.css"
import "./styles.css"

// Inside the window the system's glass (Mica on Windows, the sidebar material
// on macOS) shows through; elsewhere, a solid ground. The platform class drives
// window chrome: macOS keeps the traffic lights, Windows draws its own.
const platform = platformName()
// The update screen is this same page in the window labelled "updater" (src-tauri/src/update_screen.rs);
// in the browser mock, ?view=updater&update=available shows it.
const label = inTauri
  ? (window as { __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } } }).__TAURI_INTERNALS__?.metadata
      ?.currentWindow?.label
  : new URLSearchParams(location.search).get("view")
const updater = label === "updater"
// The in-game bar is this page too, in the transparent window labelled "ingame-bar" (src-tauri/src/ingame_bar.rs);
// in the browser mock, ?view=ingame-bar shows it.
const bar = label === "ingame-bar"
if (inTauri && platform !== "other" && !updater && !bar) document.body.classList.add("has-glass")
if (bar && inTauri) document.body.style.background = "transparent"
document.body.classList.add(platform === "macos" ? "is-mac" : "is-windows")
document.addEventListener("contextmenu", (event) => {
  if (!(event.target as HTMLElement).closest("input, textarea, [data-selectable]")) event.preventDefault()
})

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {bar ? <IngameBar /> : updater ? <UpdateScreen /> : <LauncherSocial><App /></LauncherSocial>}
  </StrictMode>,
)
