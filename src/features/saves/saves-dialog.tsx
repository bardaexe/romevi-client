// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { CheckCircle2, Download, FolderOpen, ListOrdered, MoreHorizontal, Star, Trash2 } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import { pickFile, saveFile } from "@/api/dialogs"
import { startWithSave } from "@/api/play"
import { deleteSave, exportSave, getSavesList, importSaveZip, saveCheckpoint } from "@/api/saves"
import { openFolder } from "@/api/system"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu"
import { Segmented } from "@/components/ui/segmented"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { hideHome } from "@/lib/format"
import type { SaveOption, SavesList } from "@/lib/types"
import { cn } from "@/lib/utils"
import { run } from "@/state/refresh"
import { useAlias, useProject, useSnap } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { chooseXboxFolder, SaveBackupsDialog, SaveImportDialog } from "./save-import"
import { SaveSlotsDialog, SaveTransferDialog } from "./save-transfer"

/** The selected save's own actions: its folder, and the rest in one menu. */
function SaveRowActions({ option, folder, slots, onFolder, onFavorite, onSlots, onDelete }: {
  option: SaveOption
  folder: boolean
  slots: boolean
  onFolder(): void
  onFavorite(): void
  onSlots(): void
  onDelete(): void
}) {
  const t = useT()
  const exportable = option.path ?? option.source ?? null
  const menu = !!option.source || slots || !!exportable
  return (
    <>
      {folder && (
        <Tooltip label={t("common.openFolder")}>
          <Button size="icon-sm" variant="ghost" aria-label={t("common.openFolder")} onClick={onFolder}><FolderOpen /></Button>
        </Tooltip>
      )}
      {menu && (
        <Menu>
          <Tooltip label={t("library.hero.more")}>
            <MenuTrigger asChild>
              <Button size="icon-sm" variant="ghost" aria-label={t("library.hero.more")}><MoreHorizontal /></Button>
            </MenuTrigger>
          </Tooltip>
          <MenuContent align="end">
            {option.source && <MenuItem onSelect={onFavorite}><Star /> {t("dialogs.saves.favorite")}</MenuItem>}
            {slots && <MenuItem onSelect={onSlots}><ListOrdered /> {t("saveImport.slotList.open")}</MenuItem>}
            {exportable && (
              <MenuItem
                onSelect={async () => {
                  // i18n-ignore: the suggested file name stays as it is
                  const path = await saveFile(t("dialogs.saves.exportTitle"), "ROME VI Save.zip", [{ name: t("dialogs.saves.exportType"), extensions: ["zip"] }])
                  if (path) void run(exportSave(exportable, path), t("dialogs.saves.exported"))
                }}
              >
                <Download /> {t("common.export")}
              </MenuItem>
            )}
            {exportable && (
              <>
                <MenuSeparator />
                <MenuItem className="text-bad" onSelect={onDelete}><Trash2 /> {t("common.delete")}</MenuItem>
              </>
            )}
          </MenuContent>
        </Menu>
      )}
    </>
  )
}

type SaveTab = "this_build" | "other_builds" | "favorites"

/** The Saves dialog's Import menu: a ZIP, an Xbox save folder, another launcher's saves, or a backup. */
function SaveImportMenu({ load, setSub }: { load(keep?: { tab: SaveTab; title?: string }): Promise<void>; setSub(sub: { folder: string } | "backups" | "transfer"): void }) {
  const t = useT()
  return (
    <Menu>
      <MenuTrigger asChild>
        <Button size="sm" variant="ghost">
          <Download /> {t("common.import")}
        </Button>
      </MenuTrigger>
      <MenuContent side="top">
        <MenuItem
          onSelect={async () => {
            const path = await pickFile(t("dialogs.saves.importZip"), [{ name: t("dialogs.saves.importType"), extensions: ["zip"] }])
            if (path) {
              const name = await run(importSaveZip(path))
              if (name) {
                toast.success(t("dialogs.saves.imported", { name }))
                void load({ tab: "favorites", title: name })
              }
            }
          }}
        >
          {t("saveImport.menu.zip")}
        </MenuItem>
        <MenuItem
          onSelect={async () => {
            const folder = await chooseXboxFolder()
            if (folder) setSub({ folder })
          }}
        >
          {t("saveImport.menu.folder")}
        </MenuItem>
        <MenuItem onSelect={() => setSub("transfer")}>{t("saveImport.menu.transfer")}</MenuItem>
        <MenuSeparator />
        <MenuItem onSelect={() => setSub("backups")}>{t("saveImport.menu.backups")}</MenuItem>
      </MenuContent>
    </Menu>
  )
}

export function SavesDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const { filesOk, running } = useSnap((s) => ({ filesOk: s.files.ok, running: s.job.running }))!
  const screenshot = useStore((s) => s.screenshot)
  const alias = useAlias()
  const project = useProject(repo)
  const [list, setList] = useState<SavesList | null>(null)
  const [tab, setTab] = useState<SaveTab>("this_build")
  const [index, setIndex] = useState(0)
  const [naming, setNaming] = useState<string | null>(null)
  const [deleting, setDeleting] = useState(false)
  // A drill-in: the slots of an Xbox save folder, another launcher's saves, this build's slots,
  // or its save backups.
  const [sub, setSub] = useState<{ folder: string } | "backups" | "transfer" | "slots" | null>(null)
  const load = async (keep?: { tab: SaveTab; title?: string }) => {
    const saves = await run(getSavesList(repo))
    if (!saves) return
    setList(saves)
    if (keep) {
      setTab(keep.tab)
      setIndex(Math.max(0, keep.title ? saves[keep.tab].findIndex((o) => o.title === keep.title) : 0))
    } else {
      setIndex(saves.has_current ? 0 : 1)
    }
  }
  useEffect(() => {
    void load()
  }, [repo])
  const options: SaveOption[] = list?.[tab] ?? []
  const option = options[index]
  const exportable = option?.path ?? option?.source ?? null
  const label = option?.kind === "continue" ? t("common.continue") : option?.kind === "fresh" ? t("dialogs.saves.fresh") : t("dialogs.saves.copy")
  const empty = tab === "other_builds" ? t("dialogs.saves.emptyOther") : t("dialogs.saves.emptyFavorites")
  const back = () => {
    setSub(null)
    void load({ tab: "this_build" })
  }
  if (sub === "backups") return <SaveBackupsDialog repo={repo} eyebrow={project ? alias(project).name : undefined} onBack={back} onClose={onClose} />
  if (sub === "transfer") return <SaveTransferDialog repo={repo} hasSave={list?.has_current ?? false} eyebrow={project ? alias(project).name : undefined} onBack={back} onClose={onClose} />
  if (sub === "slots") return <SaveSlotsDialog repo={repo} eyebrow={project ? alias(project).name : undefined} onBack={back} onClose={onClose} />
  if (sub) return <SaveImportDialog repo={repo} folder={sub.folder} hasSave={list?.has_current ?? false} eyebrow={project ? alias(project).name : undefined} onBack={back} onClose={onClose} />
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={project ? alias(project).name : undefined}
      title={t("dialogs.saves.title")}
      className="w-[min(560px,calc(100vw-48px))]"
      footer={
        deleting ? (
          <>
            <Button
              variant="danger-solid"
              onClick={async () => {
                if (exportable) await run(deleteSave(exportable), t("dialogs.saves.deleted"))
                setDeleting(false)
                void load({ tab })
              }}
            >
              <Trash2 /> {t("dialogs.saves.deleteSave")}
            </Button>
            <Button variant="ghost" onClick={() => setDeleting(false)}>{t("dialogs.saves.keep")}</Button>
          </>
        ) : naming != null ? (
          <>
            <Button
              variant="primary"
              disabled={!naming.trim() || !option?.source}
              onClick={async () => {
                const ok = await run(saveCheckpoint(naming, option!.source!))
                if (ok !== undefined) {
                  toast.success(t("dialogs.saves.favorited"))
                  setNaming(null)
                  void load({ tab: "favorites", title: naming.trim() })
                }
              }}
            >
              <Star /> {t("dialogs.saves.saveCheckpoint")}
            </Button>
            <Button variant="ghost" onClick={() => setNaming(null)}>{t("common.back")}</Button>
          </>
        ) : (
          <>
            <Button
              variant="primary"
              disabled={!option || !filesOk || running}
              onClick={() => {
                if (!option) return
                const choice = option.kind === "copy" ? { kind: "copy" as const, path: option.path! } : { kind: option.kind }
                void run(startWithSave(repo, choice))
                onClose()
              }}
            >
              {label}
            </Button>
            <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
            <div className="me-auto flex gap-1">
              {!screenshot && <SaveImportMenu load={load} setSub={setSub} />}
            </div>
          </>
        )
      }
    >
      <Segmented
        label={t("dialogs.saves.tabs.label")}
        className="flex w-full"
        value={tab}
        options={[{ value: "this_build", label: t("dialogs.saves.tabs.thisBuild") }, { value: "other_builds", label: t("dialogs.saves.tabs.otherBuilds") }, { value: "favorites", label: t("dialogs.saves.tabs.favorites") }] as const}
        onChange={(next) => {
          setTab(next)
          setIndex(0)
          setNaming(null)
          setDeleting(false)
        }}
      />
      <div role="radiogroup" className="mt-4 max-h-72 overflow-y-auto rounded-lg border border-line">
        {!list && <p className="flex items-center gap-2 px-3.5 py-3 text-secondary text-fg-3"><Spinner /> {t("dialogs.saves.looking")}</p>}
        {list && options.length === 0 && <p className="px-3.5 py-6 text-center text-secondary text-fg-3">{empty}</p>}
        {options.map((option, i) => {
          const selected = i === index
          const title = screenshot && tab !== "this_build" ? t("dialogs.saves.example", { n: String(i + 1).padStart(2, "0") }) : option.title
          // Where the save is says more than a sentence about it: the folder, else the detail.
          const where = option.folder && !screenshot ? (option.kind === "fresh" ? `${t("dialogs.saves.where.fresh")} ${hideHome(option.folder)}` : hideHome(option.folder)) : option.detail
          return (
            <div
              key={`${tab}-${i}`}
              className={cn("group flex items-center gap-1 border-line pe-2 not-first:border-t", selected ? "bg-accent-soft" : "hover:bg-fill-1")}
            >
              <button
                type="button"
                role="radio"
                aria-checked={selected}
                onClick={() => {
                  setIndex(i)
                  setNaming(null)
                  setDeleting(false)
                }}
                className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 py-2.5 ps-3.5 text-start outline-none focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]"
              >
                <span className={cn("grid size-4 shrink-0 place-items-center rounded-full border", selected ? "border-accent bg-accent" : "border-fg-4")}>
                  {selected && <span className="size-1.5 rounded-full bg-white" />}
                </span>
                {tab === "favorites" && <Star className="size-4 shrink-0 text-fg-3" />}
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-body font-medium text-fg">{title}</span>
                  <span className="block truncate text-caption text-fg-3" title={option.folder ?? undefined} dir={option.folder ? "ltr" : "auto"}>{where}</span>
                </span>
              </button>
              {selected && !screenshot && <SaveRowActions
                option={option}
                folder={option.kind === "continue" && tab === "this_build"}
                slots={tab === "this_build" && option.kind === "continue" && !!option.source}
                onFolder={() => void run(openFolder("build_saves", repo))}
                onFavorite={() => setNaming("")}
                onSlots={() => setSub("slots")}
                onDelete={() => setDeleting(true)}
              />}
            </div>
          )
        })}
      </div>
      {naming != null && (
        <div className="mt-4 space-y-1.5">
          <Input autoFocus value={naming} onChange={(e) => setNaming(e.target.value)} placeholder={t("dialogs.saves.checkpointExample")} aria-label={t("dialogs.saves.checkpointName")} />
          <p className="text-caption text-fg-3">{t("dialogs.saves.checkpointRule")}</p>
        </div>
      )}
      {deleting && <p className="mt-4 text-secondary text-fg-2">{t("dialogs.saves.confirmDelete", { name: option?.title ?? "" })}</p>}
      {!filesOk && (
        <p className="mt-3 flex items-center gap-2 text-secondary text-warn"><CheckCircle2 className="size-3.5" /> {t("dialogs.saves.needFiles")}</p>
      )}
    </Dialog>
  )
}
