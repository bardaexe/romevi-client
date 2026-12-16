// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { toast } from "sonner"
import { FileText, FolderOpen, Plus, Trash2 } from "lucide-react"
import { pickFile } from "@/api/dialogs"
import { addMod, removeMod, setModOn } from "@/api/mods"
import { openFolder } from "@/api/system"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { formatBytes, useT } from "@/i18n"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"

/**
 * VIctory-NVIDIA's mods folder (src-tauri/src/mods.rs): every DLL in it loads at each start.
 * Off renames a mod so the game skips it; remove asks once in the row. Below, where the
 * game's own mouse and keyboard controls are, which replaced the launcher's keyboard hook.
 */
export function ModsGroups() {
  const t = useT()
  const mods = useSettings().mods
  // Screenshot mode hides paths: the folder's has the player's Windows user name.
  const screenshot = useStore((s) => s.screenshot)
  const [removing, setRemoving] = useState<string | null>(null)
  if (!mods) return null

  const add = async () => {
    const path = await pickFile(t("settings.mods.pickTitle"), [{ name: t("settings.mods.filterName"), extensions: ["dll"] }])
    if (!path) return
    const file = await run(addMod(path))
    if (file) toast.success(t("settings.mods.added", { file }))
  }

  return (
    <>
      <Group
        title={t("settings.mods.title")}
        description={t("settings.mods.description")}
        action={
          <Button size="sm" onClick={() => void add()}>
            <Plus /> {t("settings.mods.add")}
          </Button>
        }
      >
        <Row label={t("settings.mods.folder")} hint={screenshot ? undefined : <span className="font-mono">{mods.folder}</span>}>
          <Button size="sm" variant="ghost" onClick={() => void run(openFolder("mods"))}>
            <FolderOpen /> {t("common.openFolder")}
          </Button>
        </Row>
        {mods.items.length === 0 && <Row label={<span className="text-fg-3">{t("settings.mods.empty")}</span>} />}
        {mods.items.map((mod) => (
          <Row
            key={mod.entry}
            label={<span className="font-mono">{mod.file}</span>}
            hint={mod.on ? formatBytes(mod.bytes) : `${formatBytes(mod.bytes)} · ${t("settings.mods.offHint")}`}
          >
            {removing === mod.entry ? (
              <>
                <Button
                  size="sm"
                  variant="danger-solid"
                  onClick={async () => {
                    await run(removeMod(mod.entry), t("settings.mods.removed", { file: mod.file }))
                    setRemoving(null)
                  }}
                >
                  <Trash2 /> {t("settings.mods.removeConfirm", { file: mod.file })}
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setRemoving(null)}>
                  {t("settings.mods.keep")}
                </Button>
              </>
            ) : (
              <>
                <Button size="sm" variant="ghost" onClick={() => setRemoving(mod.entry)}>
                  {t("settings.mods.remove")}
                </Button>
                <Switch
                  checked={mod.on}
                  onCheckedChange={(on) => void run(setModOn(mod.entry, on))}
                  aria-label={t("settings.mods.load", { file: mod.file })}
                />
              </>
            )}
          </Row>
        ))}
      </Group>
      <p className="px-1 text-secondary text-fg-3">{t("settings.mods.warning")}</p>

      <Group title={t("settings.mods.controlsTitle")} description={t("settings.mods.controlsDescription")}>
        <Row label={t("settings.mods.mnk")} hint={mods.bindings ? t("settings.mods.mnkHint") : `${t("settings.mods.mnkHint")} ${t("settings.mods.noBindings")}`}>
          <Button size="sm" variant="ghost" onClick={() => void run(openFolder("bindings"))}>
            <FileText /> {t("settings.mods.openBindings")}
          </Button>
        </Row>
      </Group>
    </>
  )
}
