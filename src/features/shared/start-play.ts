// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { toast } from "sonner"
import { selectProject } from "@/api/library"
import { playProject } from "@/api/play"
import { t } from "@/i18n"
import { isChannel } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** How long the note about Vice Mods VI's start prompt stays, in milliseconds. */
const ALWAYS_ALLOW_TOAST_MS = 12_000

const ALWAYS_ALLOW_TOLD = "romevi.vicemods-always-allow-told"

export async function startPlay(repo: string) {
  // A ROME VI channel build starts only into a server: Join on the Servers page starts it.
  // The build Join then starts is the selected one: this one.
  if (isChannel(repo)) {
    await run(selectProject(repo))
    useStore.getState().setView("servers")
    toast(t("servers.pickServer"))
    return
  }
  const next = await run(playProject(repo))
  if (!next) return
  const open = useStore.getState().open
  if (next.next === "presets") open({ kind: "presets", repo, choice: next.choice })
  else if (next.next === "saves") open({ kind: "saves", repo })
  else if (next.next === "vicemods_signin") open({ kind: "vicemods_signin", repo })
  else {
    toast(t("library.action.starting"))
    // The first Play with a preset: Vice Mods VI asks before it starts a build from the launcher,
    // which its own setting can skip. Said once on this PC.
    const project = useStore.getState().snap?.list.items.find((x) => x.repo === repo)
    if (project?.vicemods?.preset && !localStorage.getItem(ALWAYS_ALLOW_TOLD)) {
      localStorage.setItem(ALWAYS_ALLOW_TOLD, "1")
      toast(t("library.mods.alwaysAllow"), { duration: ALWAYS_ALLOW_TOAST_MS })
    }
  }
}
