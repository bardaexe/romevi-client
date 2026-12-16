// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Copy, ExternalLink, FolderOpen, FolderSync, Gamepad2, RefreshCw, RotateCcw, ShieldCheck, SquareTerminal, Trash2, Undo2, Wrench, X } from "lucide-react"
import { toast } from "sonner"
import { copyText } from "@/api/clipboard"
import { devRun } from "@/api/developer"
import { fixProject } from "@/api/fix"
import { rollbackProject } from "@/api/install"
import { checkRepo, removeCustom, resetPersonalFps, setCustomBuild, setIncludeExact60Fps } from "@/api/library"
import { openLink } from "@/api/links"
import { playSinglePlayer, warmProject } from "@/api/play"
import { openFolder } from "@/api/system"
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu"
import { useT } from "@/i18n"
import { shortCommit } from "@/lib/format"
import type { Project } from "@/lib/types"
import { run } from "@/state/refresh"
import { useSnap } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { askUpdate } from "./update-button"
import { CUSTOM_BUILD, chooseCustomBuild } from "./custom-build"

/** The square button beside the main one: everything else the project can do. */
export function Kebab({ project }: { project: Project }) {
  const t = useT()
  const snap = useSnap((s) => ({ settings: s.settings, files: s.files, job: s.job, active_builds: s.active_builds }))!
  const open = useStore((s) => s.open)
  const screenshot = useStore((s) => s.screenshot)
  const busy = snap.job.running || snap.active_builds > 0
  return (
    <Menu>
      <MenuTrigger asChild>
        <button
          type="button"
          aria-label={t("library.hero.more")}
          className="grid size-[54px] cursor-pointer place-items-center rounded-lg border border-white/15 bg-black/55 text-white shadow-[0_2px_10px_rgb(0_0_0/0.3)] backdrop-blur-md transition-colors hover:bg-black/70 data-[state=open]:border-accent/60 data-[state=open]:bg-black/70"
        >
          <svg viewBox="0 0 6 26" className="h-[26px] w-[6px]" fill="currentColor" aria-hidden>
            <circle cx="3" cy="3" r="2.7" />
            <circle cx="3" cy="13" r="2.7" />
            <circle cx="3" cy="23" r="2.7" />
          </svg>
        </button>
      </MenuTrigger>
      <MenuContent className="font-sans">
        {project.repo === CUSTOM_BUILD && (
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
        {project.playtime && (
          <>
            <MenuItem disabled={busy} onSelect={() => void run(resetPersonalFps(project.repo))}>
              {t("library.hero.startAverageOver")}
            </MenuItem>
            <MenuItem onSelect={() => void run(setIncludeExact60Fps(!snap.settings.include_exact_60_fps))}>
              {t(snap.settings.include_exact_60_fps ? "library.hero.skip60Fps" : "library.hero.count60Fps")}
            </MenuItem>
            <MenuSeparator />
          </>
        )}
        {project.installed && project.kind === "git" && (
          <MenuItem disabled={project.checking} onSelect={() => void run(checkRepo(project.repo))}>
            <RefreshCw /> {t("library.menu.checkUpdates")}
          </MenuItem>
        )}
        {project.installed && (
          <MenuItem disabled={busy} onSelect={() => void run(fixProject(project.repo))}>
            <ShieldCheck /> {t("library.fix")}
          </MenuItem>
        )}
        {project.installed && snap.settings.developer.on && (
          <MenuItem disabled={busy} onSelect={() => void run(devRun(project.repo))}>
            <SquareTerminal /> {t("library.menu.devRun")}
          </MenuItem>
        )}
        {project.single_player && snap.settings.developer.on && (
          // The plain game with this build's runtime and shader cache: no framework, no server.
          <MenuItem disabled={busy} onSelect={() => void run(playSinglePlayer(project.repo))}>
            <Gamepad2 /> {t("library.menu.singlePlayer")}
          </MenuItem>
        )}
        {project.installed && !project.standalone && project.kind !== "local" && (
          <MenuItem disabled={busy || !snap.files.ok} onSelect={() => void run(warmProject(project.repo))}>
            <Wrench /> {t("library.menu.warm")}
          </MenuItem>
        )}
        {project.previous_build !== null && (
          <MenuItem disabled={busy} onSelect={() => void run(rollbackProject(project.repo))}>
            <Undo2 /> {project.previous_build ? t("library.note.restoreCommit", { commit: shortCommit(project.previous_build)! }) : t("library.note.restore")}
          </MenuItem>
        )}
        {project.installed && project.kind === "git" && (
          <MenuItem disabled={snap.job.running || !!project.build_job?.running} onSelect={() => askUpdate(project.repo)}>
            <RotateCcw /> {t("library.menu.reinstall")}
          </MenuItem>
        )}
        {!screenshot && (
          <MenuItem disabled={!project.installed} onSelect={() => void run(openFolder("project_folder", project.repo))}>
            <FolderOpen /> {t("library.menu.showInFolder")}
          </MenuItem>
        )}
        {project.web_url && !screenshot && (
          <>
            <MenuItem onSelect={() => openLink(project.web_url!)}>
              <ExternalLink /> {t("library.hero.openRepo")}
            </MenuItem>
            <MenuItem onSelect={() => copyText(project.web_url!).then(() => toast.success(t("library.menu.linkCopied"))).catch((e) => toast.error(String(e)))}>
              <Copy /> {t("library.menu.copyLink")}
            </MenuItem>
          </>
        )}
        {(project.installed && project.kind !== "local") || project.custom ? <MenuSeparator /> : null}
        {project.installed && project.kind !== "local" && (
          <MenuItem tone="danger" disabled={busy} onSelect={() => open({ kind: "uninstall", repo: project.repo })}>
            <Trash2 /> {t("library.menu.uninstall")}
          </MenuItem>
        )}
        {project.custom && project.kind === "git" && (
          <MenuItem tone="danger" onSelect={() => void run(removeCustom(project.repo), t("library.menu.removed"))}>
            <X /> {t("library.menu.remove")}
          </MenuItem>
        )}
      </MenuContent>
    </Menu>
  )
}
