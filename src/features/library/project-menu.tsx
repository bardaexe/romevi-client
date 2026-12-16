// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Copy, ExternalLink, FolderOpen, FolderSync, RefreshCw, RotateCcw, Trash2, Wrench, X } from "lucide-react"
import { toast } from "sonner"
import { copyText } from "@/api/clipboard"
import { checkRepo, removeCustom, resetPersonalFps, setCustomBuild, setIncludeExact60Fps } from "@/api/library"
import { openOwnLauncher, warmProject } from "@/api/play"
import { openFolder } from "@/api/system"
import { MenuItem, MenuSeparator } from "@/components/ui/menu"
import { useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"
import { CUSTOM_BUILD, chooseCustomBuild } from "./custom-build"
import { askUpdate } from "./update-button"

/**
 * A project's menu items: the hero's "..." menu, and the sidebar row's right-click
 * menu, which also offers Update (the hero has its own button for it).
 */
export function ProjectMenuItems({ project: p, withUpdate = false }: { project: Project; withUpdate?: boolean }) {
  const t = useT()
  const open = useStore((s) => s.open)
  const screenshot = useStore((s) => s.screenshot)
  const jobRunning = useStore((s) => s.snap!.job.running)
  const busy = useStore((s) => s.snap!.job.running || s.snap!.active_builds > 0)
  const include60 = useStore((s) => s.snap!.settings.include_exact_60_fps)
  const filesOk = useStore((s) => s.snap!.files.ok)
  const building = jobRunning || !!p.build_job?.running
  return (
    <>
      {p.repo === CUSTOM_BUILD && (
        <>
          <MenuItem onSelect={() => void chooseCustomBuild(t("shell.list.pickCustom"))}>
            <FolderSync /> {t("library.menu.customFolder")}
          </MenuItem>
          <MenuItem onSelect={() => void run(setCustomBuild(null))}>
            <X /> {t("library.menu.customRemove")}
          </MenuItem>
          <MenuSeparator />
        </>
      )}
      {withUpdate && p.installed && p.update && (
        <MenuItem disabled={building} onSelect={() => askUpdate(p.repo)}>
          <RefreshCw /> {t("library.action.update")}
        </MenuItem>
      )}
      {p.playtime && (
        <>
          <MenuItem disabled={busy} onSelect={() => void run(resetPersonalFps(p.repo))}>
            {t("library.hero.startAverageOver")}
          </MenuItem>
          <MenuItem onSelect={() => void run(setIncludeExact60Fps(!include60))}>
            {t(include60 ? "library.hero.skip60Fps" : "library.hero.count60Fps")}
          </MenuItem>
        </>
      )}
      {p.installed && p.kind === "git" && (
        <MenuItem disabled={p.checking} onSelect={() => void run(checkRepo(p.repo))}>
          <RefreshCw /> {t("library.menu.checkUpdates")}
        </MenuItem>
      )}
      {p.installed && !p.standalone && p.kind !== "local" && (
        <MenuItem disabled={busy || !filesOk} onSelect={() => void run(warmProject(p.repo))}>
          <Wrench /> {t("library.menu.warm")}
        </MenuItem>
      )}
      {p.installed && p.own_launcher && (
        // The project's own app (Vesper's VesperLauncher): its overlays, cutscene skip and settings.
        <MenuItem disabled={busy} onSelect={() => void run(openOwnLauncher(p.repo))}>
          <ExternalLink /> {t(p.own_launcher.ready ? "library.menu.openOwnLauncher" : "library.menu.getOwnLauncher", { name: p.own_launcher.name })}
        </MenuItem>
      )}
      {p.installed && p.kind === "git" && (
        <MenuItem disabled={building} onSelect={() => askUpdate(p.repo)}>
          <RotateCcw /> {t("library.menu.reinstall")}
        </MenuItem>
      )}
      {!screenshot && (
        <MenuItem onSelect={() => void run(openFolder("project_folder", p.repo))} disabled={!p.installed}>
          <FolderOpen /> {t("library.menu.showInFolder")}
        </MenuItem>
      )}
      {p.web_url && !screenshot && (
        <MenuItem
          onSelect={() =>
            copyText(p.web_url!)
              .then(() => toast.success(t("library.menu.linkCopied")))
              .catch((error) => toast.error(String(error)))
          }
        >
          <Copy /> {t("library.menu.copyLink")}
        </MenuItem>
      )}
      {(p.installed && p.kind !== "local") || p.custom ? <MenuSeparator /> : null}
      {p.installed && p.kind !== "local" && (
        <MenuItem tone="danger" disabled={busy} onSelect={() => open({ kind: "uninstall", repo: p.repo })}>
          <Trash2 /> {t("library.menu.uninstall")}
        </MenuItem>
      )}
      {p.custom && p.kind === "git" && (
        <MenuItem tone="danger" onSelect={() => void run(removeCustom(p.repo), t("library.menu.removed"))}>
          <X /> {t("library.menu.remove")}
        </MenuItem>
      )}
    </>
  )
}
