// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { ClipboardPaste, Copy, Download, FileUp, MoreHorizontal, Save, Trash2 } from "lucide-react"
import { useCallback, useEffect, useState } from "react"
import { toast } from "sonner"
import { copyText } from "@/api/clipboard"
import { pickFile, saveFile } from "@/api/dialogs"
import { applyPreset, deletePreset, exportPreset, getAddons, getDetectedPreset, getPresetText, importPresetFile, importPresetText, savePreset, setAddon, setProjectArgs, setProjectSwitches, setScriptOption } from "@/api/launch"
import { openLinkInBrowser } from "@/api/system"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Group, Row } from "@/components/ui/group"
import { Input, Textarea } from "@/components/ui/input"
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { Trans, useT } from "@/i18n"
import { useDraft } from "@/lib/hooks"
import type { AddonView, Project } from "@/lib/types"
import { run } from "@/state/refresh"
import { useSettings } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { SwitchGuideRows } from "./switch-guide"

export function LaunchTab({ project }: { project: Project }) {
  const t = useT()
  const global = useSettings()
  const launch = project.launch
  const [args, setArgs] = useDraft(launch.args ?? (project.standalone ? "" : global.launch_args), (v) => void run(setProjectArgs(project.repo, v)))
  const [switches, setSwitches] = useDraft(launch.switches ?? global.extra_env, (v) => void run(setProjectSwitches(project.repo, v)))
  const options = launch.script_options
  return (
    <div className="space-y-8">
      <Group title={t("library.launch.args")} description={project.standalone ? t("library.launch.argsStandalone") : t("library.launch.argsHint")}>
        <Row stacked label={launch.args == null && !project.standalone ? t("library.launch.usingDefaultArgs") : t("library.launch.projectArgs")}>
          <Input
            value={args}
            onChange={(e) => setArgs(e.target.value)}
            // i18n-ignore: an example command line
            placeholder={project.standalone ? t("library.launch.programArgs") : "--strict -- -windowed"}
            className="font-mono text-secondary"
            aria-label={t("library.launch.argsLabel")}
            dir="ltr"
          />
          {launch.args != null && !project.standalone && (
            <Button size="sm" variant="ghost" onClick={() => void run(setProjectArgs(project.repo, null))}>{t("library.launch.useDefault")}</Button>
          )}
        </Row>
      </Group>
      {!project.standalone && (
        <Group title={t("library.launch.switches")} description={t("library.launch.switchesHint")}>
          {options && (options.ray_tracing || options.probe_rays || options.hooks) && (
            <>
              {options.ray_tracing && (
                <Row label={t("library.launch.rayTracing")}>
                  <Switch checked={launch.script_state.ray_tracing} onCheckedChange={(v) => void run(setScriptOption(project.repo, "ray_tracing", v))} aria-label={t("library.launch.rayTracing")} />
                </Row>
              )}
              {options.probe_rays && (
                <Row label={t("library.launch.probeRays")} hint={t("library.launch.probeRaysHint")}>
                  <Switch disabled={launch.script_state.ray_tracing} checked={!launch.script_state.ray_tracing && launch.script_state.probe_rays} onCheckedChange={(v) => void run(setScriptOption(project.repo, "probe_rays", v))} aria-label={t("library.launch.probeRays")} />
                </Row>
              )}
              {options.hooks && (
                <Row label={t("library.launch.hooks")}>
                  <Switch checked={launch.script_state.hooks} onCheckedChange={(v) => void run(setScriptOption(project.repo, "hooks", v))} aria-label={t("library.launch.hooks")} />
                </Row>
              )}
            </>
          )}
          <Row stacked label={launch.switches == null ? t("library.launch.usingDefaultSwitches") : t("library.launch.projectSwitches")}>
            <Textarea
              value={switches}
              onChange={(e) => setSwitches(e.target.value)}
              // i18n-ignore: an environment variable, as it is written
              placeholder="VICTORY_NAME=value"
              className="font-mono text-secondary"
              rows={4}
              aria-label={t("library.launch.switchesLabel")}
              dir="ltr"
            />
            {launch.switches != null && (
              <Button size="sm" variant="ghost" onClick={() => void run(setProjectSwitches(project.repo, null))}>{t("library.launch.useDefault")}</Button>
            )}
          </Row>
          <SwitchGuideRows project={project} text={switches} onChange={setSwitches} />
        </Group>
      )}
      {project.kind === "git" && !project.standalone && <Addons project={project} />}
      <Presets project={project} />
    </div>
  )
}


/** The add-ons for this project (addons.rs): each puts a patch series on a branch of the project's code and sets its switches. */
function Addons({ project }: { project: Project }) {
  const t = useT()
  const busy = useStore((s) => s.snap!.job.running || s.snap!.active_builds > 0)
  const [list, setList] = useState<AddonView[] | null>(null)
  const [asking, setAsking] = useState<AddonView | null>(null)
  const [working, setWorking] = useState<string | null>(null)
  const load = useCallback(() => {
    void run(getAddons(project.repo)).then((found) => setList(found ?? []))
  }, [project.repo])
  useEffect(load, [load, project.installed, project.built, project.launch.switches])
  if (!list || list.length === 0) return null

  const set = async (addon: AddonView, on: boolean) => {
    setWorking(addon.id)
    const done = await run(setAddon(project.repo, addon.id, on, on), t(on ? "library.addons.turnedOn" : "library.addons.turnedOff", { name: addon.name }))
    setWorking(null)
    if (done !== undefined) setAsking(null)
    load()
  }
  const openLink = (url: string) => void run(openLinkInBrowser(url))

  return (
    <Group title={t("library.addons.title")} description={t("library.addons.description")}>
      {list.map((addon) => {
        const status = addon.on ? (
          t("library.addons.on", { id: addon.id })
        ) : !project.installed || addon.fits === null ? (
          project.installed ? null : t("library.addons.needsInstall")
        ) : addon.fits ? (
          addon.base && t("library.addons.fits", { base: addon.base })
        ) : addon.guide_url ? (
          <Trans
            k="library.addons.notFit"
            values={{ base: addon.base ?? "" }}
            tags={{ link: (s) => <button type="button" className="cursor-pointer text-accent-fg underline-offset-2 hover:underline" onClick={() => openLink(addon.guide_url!)}>{s}</button> }}
          />
        ) : (
          t("library.addons.notFitNoGuide", { base: addon.base ?? "" })
        )
        const canTurnOn = project.installed && addon.fits !== false
        return (
          <Row
            key={addon.id}
            label={addon.name}
            hint={
              <>
                <span className="block">{addon.summary}</span>
                {status && <span className="mt-1 block">{status}</span>}
              </>
            }
          >
            {addon.source_url && (
              <Button size="sm" variant="ghost" onClick={() => openLink(addon.source_url!)}>{t("library.addons.viewSource")}</Button>
            )}
            <Switch
              checked={addon.on}
              disabled={busy || working !== null || (!addon.on && !canTurnOn)}
              onCheckedChange={(on) => (on ? setAsking(addon) : void set(addon, false))}
              aria-label={t("library.addons.toggle", { name: addon.name })}
            />
          </Row>
        )
      })}
      <Dialog
        open={asking !== null}
        onOpenChange={(open) => !open && working === null && setAsking(null)}
        dismissable={working === null}
        title={asking ? t("library.addons.confirmTitle", { name: asking.name }) : ""}
        description={asking?.warning}
        footer={
          <>
            <Button variant="primary" disabled={working !== null} onClick={() => asking && void set(asking, true)}>
              {working ? t("library.addons.working") : t("library.addons.confirm")}
            </Button>
            <Button variant="ghost" disabled={working !== null} onClick={() => setAsking(null)}>
              {t("common.cancel")}
            </Button>
          </>
        }
      >
        {asking && asking.switches.length > 0 && (
          <>
            <p className="text-secondary font-medium text-fg">{t("library.addons.switches")}</p>
            <pre className="mt-2 overflow-x-auto rounded-lg border border-line bg-fill-1 px-3 py-2 font-mono text-caption text-fg-2">{asking.switches.join("\n")}</pre>
          </>
        )}
      </Dialog>
    </Group>
  )
}

function Presets({ project }: { project: Project }) {
  const t = useT()
  const presets = useStore((s) => s.snap!.presets)
  const compatible = presets.filter((x) => !project.standalone || x.switches == null)
  const [detected, setDetected] = useState<string | null>(null)
  const [picked, setPicked] = useState<string>("")
  const [saving, setSaving] = useState<{ name: string; argsOnly: boolean } | null>(null)
  const [pasting, setPasting] = useState<string | null>(null)
  useEffect(() => {
    void run(getDetectedPreset(project.repo)).then((d) => setDetected(d ?? null))
  }, [project.repo, presets.length])
  useEffect(() => setPicked(project.launch.selected_preset ?? ""), [project.launch.selected_preset])
  const choices = [
    ...(detected ? [{ value: "__detected", label: t("library.presets.detected", { name: detected }) }] : []),
    ...compatible.map((x) => ({ value: x.name, label: x.name })),
  ]
  const value = picked || (detected ? "__detected" : "")
  const selectedName = value === "__detected" ? null : value || null
  return (
    <Group
      title={t("library.presets.title")}
      description={t("library.presets.description")}
      action={
        <Menu>
          <MenuTrigger asChild>
            <Button size="sm" variant="ghost"><MoreHorizontal /> {t("library.presets.import")}</Button>
          </MenuTrigger>
          <MenuContent align="end">
            <MenuItem
              onSelect={async () => {
                const path = await pickFile(t("library.presets.importTitle"), [{ name: t("library.presets.importFilter"), extensions: ["json", "ps1"] }])
                if (path) void run(importPresetFile(project.repo, path)).then((n) => n && toast.success(t("library.presets.imported", { name: n })))
              }}
            >
              <FileUp /> {t("library.presets.importFile")}
            </MenuItem>
            <MenuItem onSelect={() => setPasting("")}>
              <ClipboardPaste /> {t("library.presets.paste")}
            </MenuItem>
          </MenuContent>
        </Menu>
      }
    >
      <Row label={t("library.presets.preset")} hint={project.launch.selected_preset ? t("library.presets.applied", { name: project.launch.selected_preset }) : t("library.presets.noneApplied")}>
        {choices.length > 0 ? (
          <Select label={t("library.presets.preset")} value={value || choices[0].value} options={choices} onChange={setPicked} />
        ) : (
          <span className="text-secondary text-fg-3">{t("library.presets.noSaved")}</span>
        )}
        <Button size="sm" variant="secondary" disabled={choices.length === 0} onClick={() => void run(applyPreset(project.repo, selectedName ?? (value ? null : choices[0]?.value ?? null))).then((n) => n && toast.success(t("library.presets.appliedToast", { name: n })))}>
          {t("library.presets.apply")}
        </Button>
        {selectedName && (
          <Menu>
            <MenuTrigger asChild>
              <Button size="icon-sm" variant="ghost" aria-label={t("library.presets.actions")}><MoreHorizontal /></Button>
            </MenuTrigger>
            <MenuContent align="end">
              <MenuItem
                onSelect={async () => {
                  // i18n-ignore: the file's default name
                  const path = await saveFile(t("library.presets.exportTitle"), "launch-preset.json", [{ name: t("library.presets.exportFilter"), extensions: ["json"] }])
                  if (path) void run(exportPreset(selectedName, path), t("library.presets.exported"))
                }}
              >
                <Download /> {t("library.presets.exportFile")}
              </MenuItem>
              <MenuItem onSelect={() => void run(getPresetText(selectedName)).then((text) => text && copyText(text).then(() => toast.success(t("library.presets.textCopied"))))}>
                <Copy /> {t("library.presets.copyText")}
              </MenuItem>
              <MenuSeparator />
              <MenuItem tone="danger" onSelect={() => void run(deletePreset(project.repo, selectedName), t("library.presets.deleted", { name: selectedName })).then(() => setPicked(""))}>
                <Trash2 /> {t("library.presets.delete")}
              </MenuItem>
            </MenuContent>
          </Menu>
        )}
      </Row>
      {saving ? (
        <Row stacked label={t("library.presets.saveTitle")}>
          <Input autoFocus value={saving.name} onChange={(e) => setSaving({ ...saving, name: e.target.value })} placeholder={t("library.presets.name")} aria-label={t("library.presets.name")} />
          {!project.standalone && (
            <label className="flex shrink-0 items-center gap-2 text-secondary text-fg-2">
              <Switch checked={saving.argsOnly} onCheckedChange={(argsOnly) => setSaving({ ...saving, argsOnly })} aria-label={t("library.presets.argsOnly")} /> {t("library.presets.argsOnly")}
            </label>
          )}
          <Button size="sm" variant="primary" disabled={!saving.name.trim()} onClick={() => void run(savePreset(project.repo, saving.name, !saving.argsOnly)).then((n) => { if (n) { toast.success(t("library.presets.saved", { name: n })); setSaving(null); setPicked(n) } })}>
            {t("common.save")}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => setSaving(null)}>{t("common.cancel")}</Button>
        </Row>
      ) : pasting != null ? (
        <Row stacked label={t("library.presets.pasteTitle")}>
          <Textarea autoFocus value={pasting} onChange={(e) => setPasting(e.target.value)} rows={3} className="font-mono text-secondary" aria-label={t("library.presets.text")} dir="ltr" />
          <Button size="sm" variant="primary" disabled={!pasting.trim()} onClick={() => void run(importPresetText(project.repo, pasting)).then((n) => { if (n) { toast.success(t("library.presets.imported", { name: n })); setPasting(null) } })}>
            {t("library.presets.import")}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => setPasting(null)}>{t("common.cancel")}</Button>
        </Row>
      ) : (
        <Row label={t("library.presets.saveAs")} hint={t("library.presets.saveAsHint")}>
          <Button size="sm" variant="secondary" onClick={() => setSaving({ name: "", argsOnly: false })}><Save /> {t("library.presets.saveAsButton")}</Button>
        </Row>
      )}
    </Group>
  )
}
