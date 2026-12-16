// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Check, Download, FolderOpen, Search } from "lucide-react"
import { pickFolder } from "@/api/dialogs"
import { findGameFiles, installTools, setGameDir } from "@/api/fix"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { startPlay } from "@/features/shared/start-play"
import { requestInstall } from "@/features/shared/trust"
import { formatList, useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias, useFiles, useProject, useSnap } from "@/state/snapshot"

/** Everything a project needs before Install or Play, each with its fix, in order. */
export function SetupDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const { tools, job, platform } = useSnap((s) => ({ tools: s.tools, job: s.job, platform: s.brand.platform }))!
  const files = useFiles()
  const alias = useAlias()
  const project = useProject(repo)
  if (!project) return null
  const toolsBusy = job.running && !job.repo
  const needTools = !project.installed && project.kind === "git"
  const needFiles = !project.standalone
  const toolsOk = !needTools || !!tools?.ready
  const filesOk = !needFiles || files.ok
  const ready = toolsOk && filesOk
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={alias(project).name}
      title={project.installed ? t("dialogs.setup.titlePlay") : t("dialogs.setup.titleInstall")}
      description={ready ? t("dialogs.setup.ready") : t("dialogs.setup.needed")}
      footer={
        <>
          <Button
            variant="primary"
            disabled={!ready || job.running}
            onClick={() => {
              onClose()
              if (project.installed) void startPlay(project.repo)
              else requestInstall(project)
            }}
          >
            {project.installed ? t("common.play") : t("common.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{ready ? t("dialogs.setup.notNow") : t("common.later")}</Button>
        </>
      }
    >
      <ol className="space-y-2">
        {needTools && (
          <Step
            stepNumber={1}
            done={toolsOk}
            title={t("dialogs.setup.tools.title")}
            detail={!tools ? t("dialogs.setup.tools.checking") : tools.ready ? t("dialogs.setup.tools.ready") : toolsBusy ? job.stage : t(platform === "macos" ? "dialogs.setup.tools.missingMac" : platform === "linux" ? "dialogs.setup.tools.missingLinux" : "dialogs.setup.tools.missing", { tools: formatList(tools.missing) })}
          >
            {tools && !tools.ready && (
              <Button size="sm" disabled={job.running} onClick={() => void run(installTools())}>
                {toolsBusy ? <Spinner className="text-white" /> : <Download />} {toolsBusy ? t("dialogs.setup.tools.installing") : t("common.install")}
              </Button>
            )}
          </Step>
        )}
        {needFiles && (
          <Step
            stepNumber={needTools ? 2 : 1}
            done={filesOk}
            title={t("dialogs.setup.files.title")}
            detail={files.ok ? t("dialogs.setup.files.found") : files.unplugged ? t("dialogs.setup.files.unplugged") : files.find_error ?? (files.chosen ? t("dialogs.setup.files.missing", { files: formatList(files.missing) }) : t("dialogs.setup.files.hint"))}
          >
            {!filesOk && (
              <>
                <Button size="sm" variant="ghost" disabled={files.searching} onClick={() => void run(findGameFiles())}>
                  {files.searching ? <Spinner /> : <Search />} {t("common.find")}
                </Button>
                <Button size="sm" onClick={async () => { const folder = await pickFolder(t("dialogs.setup.files.pick")); if (folder) void run(setGameDir(folder)) }}>
                  <FolderOpen /> {t("common.choose")}
                </Button>
              </>
            )}
          </Step>
        )}
      </ol>
    </Dialog>
  )
}

function Step({ stepNumber, done, title, detail, children }: { stepNumber: number; done: boolean; title: string; detail: string; children?: React.ReactNode }) {
  return (
    <li className="flex items-center gap-3.5 rounded-lg border border-line bg-fill-1 p-3.5">
      <span className={cn("grid size-7 shrink-0 place-items-center rounded-full text-secondary font-semibold", done ? "bg-ok/15 text-ok" : "bg-fill-3 text-fg-2")}>
        {done ? <Check className="size-4" /> : stepNumber}
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-body font-medium text-fg">{title}</p>
        <p className="text-secondary text-fg-3">{detail}</p>
      </div>
      <div className="flex shrink-0 gap-1.5">{children}</div>
    </li>
  )
}
