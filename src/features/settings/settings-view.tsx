// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { pickFile, pickFolder } from "@/api/dialogs"
import { clearCache, findGameFiles, installTools, scanStorage, setGameDir } from "@/api/fix"
import { clearPrevious } from "@/api/install"
import { setDefaultGraphics } from "@/api/launch"
import { findBuilds } from "@/api/library"
import { openLink } from "@/api/links"
import { chooseCacheDir, chooseInstallDir, chooseSavesDir, downloadNvidiaFiles, resetCacheDir, resetInstallDir, resetSavesDir, setDiscordPresence, setFsrDll, setGameplayTelemetry, setSaveProtection, setSettings, setUpdateWarning } from "@/api/settings"
import { openFolder } from "@/api/system"
import { checkUpdate, updateNow } from "@/api/updater"
import { NeverAskShareRow } from "@/features/bench/never-ask-row"
import { QuitHotkeyRow } from "@/features/overlay/quit-hotkey-row"
import { IngameBarRow } from "@/features/overlay/settings-row"
import { AccountGroups } from "@/features/settings/account"
import { ControllerKeysGroup, PsPadsGroup } from "@/features/settings/controller-keys"
import { DeveloperGroups } from "@/features/settings/developer"
import { LinuxRunnerGroup, MacRunnerGroup, MetalfxRows } from "@/features/settings/mac-runner"
import { ModsGroups } from "@/features/settings/mods"
import { GraphicsGroups, RuntimeGroup } from "@/features/shared/graphics-groups"
import { LanguagePacks, LanguageSelect } from "@/features/shared/language-select"
import { updateError } from "@/features/shared/launcher-update"
import { PAGE_COLUMN } from "@/lib/layout"
import { cn } from "@/lib/utils"
import { useCallback, useEffect, useRef, useState } from "react"
import type * as React from "react"
import { ExternalLink, FolderOpen, RefreshCw, Search } from "lucide-react"
import { Button } from "@/components/ui/button"
import { FlatGroups, Group, Row } from "@/components/ui/group"
import { Input, Textarea } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { run } from "@/state/refresh"
import { useFiles, useProjects, useSettings, useSnap, useUpdater } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { BackdropPicker } from "./backdrop-picker"
import { ThemeRows } from "./theme-picker"
import { formatBytes, formatList, Trans, useT } from "@/i18n"
import { useDraft } from "@/lib/hooks"
import { validProxy } from "@/lib/proxy"
import type { StorageView } from "@/lib/types"
import { type SectionId, useCurrentSection } from "./sections"

/** One Settings section as a flat list of rows; the sidebar (SettingsNav) chooses which. */
export function SettingsView() {
  const t = useT()
  const s = useSettings()
  const u = useUpdater()
  const files = useFiles()
  const { tools, brand, version } = useSnap((x) => ({ tools: x.tools, brand: x.brand, version: x.version }))!
  const busy = useStore((x) => x.snap!.job.running || x.snap!.active_builds > 0)
  const projects = useProjects()
  const screenshot = useStore((s) => s.screenshot)
  const setScreenshot = useStore((s) => s.setScreenshot)
  const [gameDir, setGameDirDraft] = useDraft(s.game_dir, (v) => void run(setGameDir(v)), 600)
  const [args, setArgs] = useDraft(s.launch_args, (v) => void run(setSettings({ launch_args: v })))
  const [env, setEnv] = useDraft(s.extra_env, (v) => void run(setSettings({ extra_env: v })))
  const [proxy, setProxy] = useState(s.proxy_url)
  useEffect(() => setProxy(s.proxy_url), [s.proxy_url])
  const proxyValid = !proxy.trim() || validProxy(proxy)
  // On a Mac, Windows builds run through a runner (CrossOver or Wine) and DLSS goes through MetalFX.
  const mac = brand.platform === "macos"

  const current = useCurrentSection()
  const pane = useRef<HTMLDivElement>(null)

  const bodies: Record<SectionId, () => React.ReactNode> = {
    general: () => (
      <>
        <Group>
          <LanguageRow />
        </Group>
        <Group title={t("settings.privacy.title")}>
          <Row label={t("settings.privacy.screenshot")} hint={t("settings.privacy.screenshotHint")}>
            <Switch checked={screenshot} onCheckedChange={setScreenshot} aria-label={t("settings.privacy.screenshot")} />
          </Row>
          <NeverAskShareRow />
          <Row label={t("settings.privacy.telemetry")} hint={t("settings.privacy.telemetryHint")}>
            <Switch
              checked={s.gameplay_telemetry ?? true}
              onCheckedChange={(value) => void run(setGameplayTelemetry(value))}
              aria-label={t("settings.privacy.telemetry")}
            />
          </Row>
          <Row label={t("settings.privacy.discord")} hint={t("settings.privacy.discordHint")}>
            <Switch
              checked={s.discord_presence ?? true}
              onCheckedChange={(value) => void run(setDiscordPresence(value))}
              aria-label={t("settings.privacy.discord")}
            />
          </Row>
        </Group>
        {screenshot && <p className="text-secondary text-fg-3">{t("settings.privacy.othersHidden")}</p>}
        {/* The version stays in sight beside the title, even while a failed check fills the row's hint. */}
        <Group title={t("settings.updates.title")} description={t("settings.updates.version", { version: version })}>
          <Row
            label={
              u.state === "available"
                ? t("settings.updates.available", { tag: u.tag ?? "" })
                : u.state === "downloaded"
                  ? t("settings.updates.ready")
                  : u.state === "checking"
                    ? t("settings.updates.checking")
                    : u.state === "downloading"
                      ? t("settings.updates.downloading")
                      : u.state === "failed"
                        ? t("settings.updates.failed")
                        : t("settings.updates.current")
            }
            hint={u.restart_error ?? updateError(u, t)}
          >
            {/* Linux updates from the release's page, which update_now opens there. */}
            {u.state === "available" && <Button size="sm" variant="primary" disabled={busy} onClick={() => void run(updateNow())}>{u.self_update ? t("settings.updates.install") : t("shell.update.page")}</Button>}
            {u.state === "downloaded" && <Button size="sm" variant="primary" disabled={busy} onClick={() => void run(updateNow())}>{t("settings.updates.restart")}</Button>}
            {(u.state === "checking" || u.state === "downloading") && <Spinner />}
            {!["available", "downloaded", "checking", "downloading"].includes(u.state) && <Button size="sm" onClick={() => void run(checkUpdate())}>{t("settings.updates.check")}</Button>}
            {/* While GitHub limits the check, the releases page is the way to the update. */}
            {u.limited_until ? (
              <Button size="sm" variant="primary" onClick={() => openLink(u.releases)}>{t("shell.update.page")}</Button>
            ) : (
              <Button size="sm" variant="ghost" onClick={() => openLink(u.releases)}>{t("settings.updates.notes")}</Button>
            )}
          </Row>
          <Row label={t("settings.updates.warn")} hint={t("settings.updates.warnHint")}>
            <Switch
              checked={!s.skip_update_warning}
              onCheckedChange={(v) => void run(setUpdateWarning(v))}
              aria-label={t("settings.updates.warn")}
            />
          </Row>
        </Group>
      </>
    ),
    appearance: () => (
      <Group>
        <ThemeRows />
      </Group>
    ),
    background: () => (
      <Group>
        <BackdropPicker />
      </Group>
    ),
    game: () => (
      <>
        <Group title={t("settings.gameFiles.title")} description={t("settings.gameFiles.description")}>
          <Row stacked label={t("settings.gameFiles.folder")}>
            <Input dir="ltr" value={gameDir} onChange={(e) => setGameDirDraft(e.target.value)} placeholder={t("settings.gameFiles.placeholder")} className="font-mono text-secondary" aria-label={t("settings.gameFiles.label")} />
            <Button size="md" onClick={async () => { const d = await pickFolder(t("settings.gameFiles.pickTitle")); if (d) void run(setGameDir(d)) }}>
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
        {s.developer.on && (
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
        {mac && <MacRunnerGroup runner={s.mac_runner} />}
        {brand.platform === "linux" && <LinuxRunnerGroup runner={s.mac_runner} />}
      </>
    ),
    graphics: () => (
      <>
        <GraphicsGroups graphics={s.graphics} onChange={(graphics) => void run(setDefaultGraphics(graphics))} />
        {projects.some((p) => p.launch_profile) && (
          <RuntimeGroup graphics={s.graphics} onChange={(graphics) => void run(setDefaultGraphics(graphics))} />
        )}
        <Group
          title={mac ? t("settings.upscalingMac.title") : t("settings.upscaling.title")}
          description={mac ? t("settings.upscalingMac.description") : t("settings.upscaling.description")}
        >
          {mac ? (
            <MetalfxRows runner={s.mac_runner} />
          ) : (
            <Row
              label={t("settings.nvidia.title")}
              hint={s.nvidia.busy ? s.nvidia.status ?? "" : s.nvidia.status ?? (s.nvidia.ready ? t("settings.nvidia.ready") : t("settings.nvidia.missing"))}
            >
              <Button size="sm" variant="primary" disabled={s.nvidia.busy} onClick={() => void run(downloadNvidiaFiles())}>
                {t("settings.nvidia.get")}
              </Button>
            </Row>
          )}
          <Row label={t("settings.fsr.title")} hint={s.fsr_dll ? (s.fsr_ok ? s.fsr_dll : t("settings.fsr.gone")) : t("settings.fsr.none")}>
            <div className="flex gap-2">
              <Button
                size="sm"
                onClick={async () => {
                  const path = await pickFile(t("settings.fsr.pickTitle"), [{ name: t("settings.fsr.filter"), extensions: ["dll"] }])
                  if (path) void run(setFsrDll(path))
                }}
              >
                {t("settings.fsr.choose")}
              </Button>
              {s.fsr_dll && (
                <Button size="sm" variant="ghost" onClick={() => void run(setFsrDll(null))}>
                  {t("settings.fsr.clear")}
                </Button>
              )}
            </div>
          </Row>
        </Group>
      </>
    ),
    launch: () => (
      <Group>
        <Row label={t("settings.shaders.playOnOpen")} hint={t("settings.shaders.playOnOpenHint")}>
          <Switch checked={s.play_on_open} onCheckedChange={(v) => void run(setSettings({ play_on_open: v }))} aria-label={t("settings.shaders.playOnOpen")} />
        </Row>
        <IngameBarRow />
        <QuitHotkeyRow />
        {brand.platform === "windows" && (
          <Row label={t("settings.shaders.strictHandles")} hint={t("settings.shaders.strictHandlesHint")}>
            <Switch checked={s.pages_strict_handles} onCheckedChange={(v) => void run(setSettings({ pages_strict_handles: v }))} aria-label={t("settings.shaders.strictHandles")} />
          </Row>
        )}
        {/* The launcher's own warm-up acts on VIctory builds a developer runs; a ROME VI build prepares its shaders in its Game settings. */}
        {s.developer.on && (
          <>
            <Row label={t("settings.shaders.warm")} hint={t("settings.shaders.warmHint")}>
              <Switch checked={s.warm_before_play} onCheckedChange={(v) => void run(setSettings({ warm_before_play: v }))} aria-label={t("settings.shaders.warm")} />
            </Row>
            <Row label={t("settings.shaders.pipelines")} hint={t("settings.shaders.pipelinesHint")}>
              <Switch checked={s.warm_pipelines} onCheckedChange={(v) => void run(setSettings({ warm_pipelines: v }))} aria-label={t("settings.shaders.pipelines")} />
            </Row>
          </>
        )}
        <Row stacked label={t("settings.shaders.args")} hint={t("settings.shaders.argsHint")}>
          <Input
            dir="ltr"
            value={args}
            onChange={(e) => setArgs(e.target.value)}
            // i18n-ignore: an example command line
            placeholder="--strict -- -title-argument"
            className="font-mono text-secondary"
            aria-label={t("settings.shaders.args")}
          />
        </Row>
        <Row stacked label={t("settings.shaders.switches")} hint={t("settings.shaders.switchesHint")}>
          <Textarea
            dir="ltr"
            value={env}
            onChange={(e) => setEnv(e.target.value)}
            // i18n-ignore: an environment variable, as it is written
            placeholder="VICTORY_NAME=value"
            rows={3}
            className="font-mono text-secondary"
            aria-label={t("settings.shaders.switches")}
          />
        </Row>
      </Group>
    ),
    controller: () => (
      <>
        <PsPadsGroup />
        <ControllerKeysGroup />
      </>
    ),
    mods: () => <ModsGroups />,
    network: () => (
      <Group>
        <Row stacked label={t("settings.network.proxy")} hint={t("settings.network.hint")}>
          <div className="flex w-full gap-2">
            <Input dir="ltr" value={proxy} onChange={(e) => setProxy(e.target.value)} className="font-mono text-secondary" aria-label={t("settings.network.proxy")} />
            <Button size="sm" disabled={!proxyValid || proxy.trim() === s.proxy_url} onClick={() => void run(setSettings({ proxy_url: proxy.trim() }))}>{t("settings.network.save")}</Button>
          </div>
          {!proxyValid && <p className="text-caption text-bad">{t("settings.network.invalid")}</p>}
        </Row>
      </Group>
    ),
    storage: () => (
      <>
        <Group>
          <Row label={t("settings.storage.installFolder")} hint={<span className="font-mono break-all" data-selectable>{s.workspace}</span>}>
            <Button size="sm" disabled={busy} onClick={async () => { const d = await pickFolder(t("settings.storage.pickTitle")); if (d) void run(chooseInstallDir(d)).then(() => offerFound(d)) }}>{t("common.change")}</Button>
            {s.install_dir_custom && <Button size="sm" variant="ghost" disabled={busy} onClick={() => void run(resetInstallDir())}>{t("settings.storage.useDefault")}</Button>}
          </Row>
          <Row label={t("settings.storage.cacheFolder")} hint={<><span className="font-mono break-all" data-selectable>{s.cache_dir}</span><br />{t("settings.storage.cacheHint")}</>}>
            <Button size="sm" variant="ghost" onClick={() => void run(openFolder("cache"))} aria-label={t("common.openFolder")}><FolderOpen /></Button>
            <Button size="sm" disabled={busy} onClick={async () => { const d = await pickFolder(t("settings.storage.cachePickTitle")); if (d) void run(chooseCacheDir(d)) }}>{t("common.change")}</Button>
            {s.cache_dir_custom && <Button size="sm" variant="ghost" disabled={busy} onClick={() => void run(resetCacheDir())}>{t("settings.storage.useDefault")}</Button>}
          </Row>
          <Row label={t("settings.storage.savesFolder")} hint={<><span className="font-mono break-all" data-selectable>{s.saves_dir}</span><br />{s.saves_shared ? t("settings.storage.savesSharedHint") : t("settings.storage.savesOwnHint")}</>}>
            <Button size="sm" variant="ghost" onClick={() => void run(openFolder("saves"))} aria-label={t("common.openFolder")}><FolderOpen /></Button>
            <Button size="sm" disabled={busy} onClick={async () => { const d = await pickFolder(t("settings.storage.savesPickTitle")); if (d) void run(chooseSavesDir(d)) }}>{t("common.change")}</Button>
            {s.saves_shared && <Button size="sm" variant="ghost" disabled={busy} onClick={() => void run(resetSavesDir())}>{t("settings.storage.savesOwn")}</Button>}
          </Row>
          <Row label={t("settings.storage.saveProtection")} hint={t("settings.storage.saveProtectionHint")}>
            <Switch checked={s.save_protection} onCheckedChange={(enabled) => void run(setSaveProtection(enabled))} aria-label={t("settings.storage.saveProtection")} />
          </Row>
          <Row label={t("settings.storage.backgrounds")} hint={t("settings.storage.backgroundsHint")}>
            <Button size="sm" onClick={() => void run(openFolder("backgrounds"))}><FolderOpen /> {t("common.openFolder")}</Button>
          </Row>
        </Group>
        <DiskSpace />
      </>
    ),
    account: () => <AccountGroups />,
    developer: () => <DeveloperGroups />,
    about: () => (
      <Group>
        {brand.support && (
          <Row label={t("settings.about.support")} hint={t("settings.about.supportHint")}>
            <Button size="sm" variant="ghost" onClick={() => openLink(brand.support)}><ExternalLink /> {brand.support_label}</Button>
          </Row>
        )}
        <Row label={t("settings.about.by", { name: brand.name, team: brand.team })} hint={t("settings.about.madeBy")}>
          <Button size="sm" variant="ghost" onClick={() => openLink(brand.site)}><ExternalLink /> {brand.site_label}</Button>
        </Row>
        <Row label={t("settings.about.launcherOrigin")} hint={t("settings.about.launcherLicense")} />
        <Row label={t("settings.about.licenses")} hint={t("settings.about.licensesHint")}>
          <Button size="sm" variant="ghost" onClick={() => useStore.getState().open({ kind: "licenses" })}>{t("common.read")}</Button>
        </Row>
        <Row label={t("settings.about.legal")} hint={t("settings.about.legalNote")}>
          <Button size="sm" variant="ghost" onClick={() => useStore.getState().open({ kind: "notice" })}>{t("common.read")}</Button>
        </Row>
      </Group>
    ),
  }
  // A new section starts at its top.
  useEffect(() => {
    pane.current?.scrollTo({ top: 0 })
  }, [current.id])

  return (
    <div ref={pane} id="settings-pane" className="h-full overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6" />
      <FlatGroups>
        <section aria-labelledby="settings-section-title" className={cn(PAGE_COLUMN, "space-y-10 pb-16")}>
          <header>
            <h2 id="settings-section-title" className="font-display text-section font-semibold text-fg">
              {current.label}
            </h2>
            {current.description && <p className="mt-1 max-w-[680px] text-secondary text-fg-3">{current.description}</p>}
          </header>
          {bodies[current.id]()}
        </section>
      </FlatGroups>
    </div>
  )
}

function LanguageRow() {
  const t = useT()
  return (
    <>
      <Row label={t("settings.language.label")} hint={t("settings.language.hint")}>
        <LanguageSelect />
      </Row>
      <Row label={t("settings.language.packs")} hint={t("settings.language.packsHint")}>
        <LanguagePacks />
      </Row>
    </>
  )
}

/** What ROME VI takes on disk, largest first, and the parts that are safe to clear.
 *  Projects with nothing on disk are left out. Saves are counted but never offered. */
function DiskSpace() {
  const t = useT()
  const busy = useStore((s) => s.snap!.job.running || s.snap!.active_builds > 0)
  const [view, setView] = useState<StorageView | null>(null)
  const [scanning, setScanning] = useState(false)
  // The button waiting for its second click, as "cache:<slug>" or "previous:<slug>".
  const [armed, setArmed] = useState<string | null>(null)

  const scan = useCallback(async () => {
    setScanning(true)
    const next = await run(scanStorage())
    if (next) setView(next)
    setScanning(false)
  }, [])

  useEffect(() => {
    void scan()
  }, [scan])

  const clear = async (kind: "cache" | "previous", repo: string, key: string) => {
    if (armed !== key) {
      setArmed(key)
      return
    }
    setArmed(null)
    await run(
      kind === "cache" ? clearCache(repo) : clearPrevious(repo),
      kind === "cache" ? t("settings.disk.cacheCleared") : t("settings.disk.previousCleared"),
    )
    await scan()
  }

  const rows = (view?.projects ?? [])
    .map((p) => ({ ...p, total: p.sources + p.builds + p.previous + p.cache + p.saves }))
    .filter((p) => p.total > 0)
    .sort((a, b) => b.total - a.total)
  const freeable = rows.reduce((sum, p) => sum + p.previous + p.cache, 0)

  return (
    <Group title={t("settings.disk.title")} description={t("settings.disk.description")}>
      <Row
        label={view ? t("settings.disk.total", { size: formatBytes(view.total_bytes) }) : t("settings.disk.measuring")}
        hint={
          view && (
            <>
              {view.free_bytes != null && t("settings.disk.free", { free: formatBytes(view.free_bytes) })}{" "}
              {freeable > 0 ? t("settings.disk.freeable", { size: formatBytes(freeable) }) : t("settings.disk.nothingToFree")}
            </>
          )
        }
      >
        <Button size="sm" variant="ghost" disabled={scanning} onClick={() => void scan()}>
          {scanning ? <Spinner /> : <RefreshCw />} {t("common.refresh")}
        </Button>
      </Row>
      {view && rows.length === 0 && <p className="py-4 text-secondary text-fg-3">{t("settings.disk.empty")}</p>}
      {rows.map((row) => {
        const cacheKey = `cache:${row.slug}`
        const previousKey = `previous:${row.slug}`
        const parts = [
          row.builds > 0 && t("settings.disk.build", { size: formatBytes(row.builds) }),
          row.sources > 0 && t("settings.disk.sources", { size: formatBytes(row.sources) }),
          row.previous > 0 && t("settings.disk.previous", { size: formatBytes(row.previous) }),
          row.cache > 0 && t("settings.disk.cache", { size: formatBytes(row.cache) }),
          row.saves > 0 && t("settings.disk.saves", { size: formatBytes(row.saves) }),
        ].filter(Boolean)
        return (
          <div key={row.slug} className="py-4">
            <div className="flex items-baseline justify-between gap-4">
              <span className="min-w-0 truncate text-lead text-fg">{row.label}</span>
              <span className="shrink-0 text-body font-medium tabular-nums text-fg">{formatBytes(row.total)}</span>
            </div>
            <p className="mt-0.5 text-secondary text-fg-3">{parts.join(" · ")}</p>
            {(row.previous > 0 || row.cache > 0) && (
              <div className="mt-2 flex flex-wrap gap-2">
                {row.previous > 0 && (
                  <Button size="sm" variant="ghost" disabled={busy || scanning} onClick={() => void clear("previous", row.repo, previousKey)}>
                    {armed === previousKey ? t("common.confirm") : t("settings.disk.clearPrevious", { size: formatBytes(row.previous) })}
                  </Button>
                )}
                {row.cache > 0 && (
                  <Button size="sm" variant="ghost" disabled={busy || scanning} onClick={() => void clear("cache", row.repo, cacheKey)}>
                    {armed === cacheKey ? t("common.confirm") : t("settings.disk.clearCache", { size: formatBytes(row.cache) })}
                  </Button>
                )}
              </div>
            )}
          </div>
        )
      })}
      {view && view.other_bytes > 0 && (
        <div className="flex items-baseline justify-between gap-4 py-4">
          <span className="text-body text-fg-2">{t("settings.disk.elsewhere")}</span>
          <span className="shrink-0 text-body tabular-nums text-fg-2">{formatBytes(view.other_bytes)}</span>
        </div>
      )}
    </Group>
  )
}

function Dot({ ok }: { ok: boolean }) {
  return <span className={ok ? "size-2 rounded-full bg-ok" : "size-2 rounded-full bg-bad"} aria-hidden />
}

function FilesStatus() {
  const t = useT()
  const f = useFiles()
  if (!f.chosen) return <span className="text-secondary text-fg-3">{t("settings.gameFiles.none")}</span>
  if (f.ok) return <span className="flex items-center gap-2 text-secondary text-ok"><Dot ok /> {t("settings.gameFiles.ok")}</span>
  if (f.unplugged) return <span className="flex items-center gap-2 text-secondary text-bad"><Dot ok={false} /> {t("settings.gameFiles.unplugged")}</span>
  if (f.empty) return <span className="flex items-center gap-2 text-secondary text-bad"><Dot ok={false} /> {t("settings.gameFiles.empty")}</span>
  return (
    <span className="flex max-w-80 flex-wrap items-center justify-end gap-x-2 text-secondary text-bad">
      <Dot ok={false} />
      <Trans k="settings.gameFiles.missing" values={{ files: f.missing.join(", ") }} tags={{ files: (list) => <span className="font-mono text-caption text-fg-2">{list}</span> }} />
    </span>
  )
}

/**
 * After the player chooses an install folder: builds already in that folder (their checkouts and
 * releases beside the launcher's own) are offered at once in Add a build › On this PC.
 */
async function offerFound(folder: string) {
  try {
    const found = await findBuilds(folder)
    if (found.some((f) => !f.skip)) useStore.getState().open({ kind: "import", folder })
  } catch {
    // Nothing to offer: the folder can't be read, or holds no build.
  }
}
