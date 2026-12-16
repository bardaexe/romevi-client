// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { pickFolder } from "@/api/dialogs"
import { findGameFiles, installTools, setGameDir } from "@/api/fix"
import { LinuxRunnerGroup, MacRunnerGroup } from "@/features/settings/mac-runner"
import { FolderOpen, Search } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { run } from "@/state/refresh"
import { useFiles, useSettings, useSnap } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { formatList, useT } from "@/i18n"
import { Dot, FilesStatus } from "./files-status"

/** Settings › Game: the game files, the build tools (Developer mode) and the Mac or Linux runner. */
export function GameSection({ gameDir, setGameDirDraft }: { gameDir: string; setGameDirDraft(value: string): void }) {
  const t = useT()
  const settings = useSettings()
  const files = useFiles()
  const { tools, brand } = useSnap((x) => ({ tools: x.tools, brand: x.brand }))!
  const busy = useStore((x) => x.snap!.job.running || x.snap!.active_builds > 0)
  // On a Mac, Windows builds run through a runner (CrossOver or Wine) and DLSS goes through MetalFX.
  const mac = brand.platform === "macos"
  return (
    <>
      <Group title={t("settings.gameFiles.title")} description={t("settings.gameFiles.description")}>
        <Row stacked label={t("settings.gameFiles.folder")}>
          <Input dir="ltr" value={gameDir} onChange={(e) => setGameDirDraft(e.target.value)} placeholder={t("settings.gameFiles.placeholder")} className="font-mono text-secondary" aria-label={t("settings.gameFiles.label")} />
          <Button size="md" onClick={async () => { const folder = await pickFolder(t("settings.gameFiles.pickTitle")); if (folder) void run(setGameDir(folder)) }}>
            <FolderOpen /> {t("common.choose")}
          </Button>
          <Button size="md" variant="ghost" disabled={files.searching} onClick={() => void run(findGameFiles())}>
            {files.searching ? <Spinner /> : <Search />} {files.searching ? t("settings.gameFiles.searching") : t("settings.gameFiles.find")}
          </Button>
        </Row>
        <Row label={t("settings.gameFiles.status")} hint={files.find_error ?? undefined}>
          <FilesStatus />
        </Row>
      </Group>
      {/* Build tools are for developers: players install channels, they don't build them. */}
      {settings.developer.on && (
        <Group title={t("settings.tools.title")} description={t("settings.tools.description")}>
          <Row
            label={!tools ? t("common.checking") : tools.ready ? t("settings.tools.ready") : t("settings.tools.missing", { tools: formatList(tools.missing) })}
            hint={tools && !tools.ready ? t(brand.platform === "macos" ? "settings.tools.hintMac" : brand.platform === "linux" ? "settings.tools.hintLinux" : "settings.tools.hint") : undefined}
          >
            {tools && !tools.ready && <Button size="sm" variant="primary" disabled={busy} onClick={() => void run(installTools())}>{t("settings.tools.install")}</Button>}
            {tools?.ready && <Dot ok />}
          </Row>
        </Group>
      )}
      {mac && <MacRunnerGroup runner={settings.mac_runner} />}
      {brand.platform === "linux" && <LinuxRunnerGroup runner={settings.mac_runner} />}
    </>
  )
}
