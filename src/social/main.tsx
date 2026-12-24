// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The overlay in the game: the launcher's own app in another shell, drawn by the
// game's `romevi-nui.exe` (Servo) and answered by the launcher (src-tauri/src/window/social/).
// Nothing about builds is in it. `pnpm dev` and /social.html show it over a picture of a game.

import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { framed, inGame } from "@/lib/shell"
import { LauncherSocial } from "@/features/social/host"
import { useStore } from "@/state/store"
import { followInputKind } from "./input-kind"
import { paintIcons } from "./icon-colour"
import { Overlay } from "./overlay"
import { Preview } from "./preview"
import "./overlay.css"

document.documentElement.dataset.overlay = ""
useStore.setState({ view: "servers" })
followInputKind()
// Only its engine draws icons as pictures of their own.
if (inGame) paintIcons()

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {inGame || framed ? (
      <LauncherSocial>
        <Overlay />
      </LauncherSocial>
    ) : (
      <Preview />
    )}
  </StrictMode>,
)
