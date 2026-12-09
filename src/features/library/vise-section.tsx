import { useCallback, useEffect, useRef, useState } from "react"
import { ChevronLeft, ChevronRight, Plus, Trash2 } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { act, openLink } from "@/lib/api"
import { run } from "@/lib/store"
import type { Action, ViseMod, ViseView } from "@/lib/types"
import { cn } from "@/lib/utils"

/** The VISE section's view for the build shown, asked again while a change or a check runs. */
export function useVise() {
  const [view, setView] = useState<ViseView | null>(null)
  const [repo, setRepo] = useState<string | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const live = useRef(true)
  const ask = useCallback((refresh: boolean, build: string | null = null, tries = 0) => {
    clearTimeout(timer.current)
    act<ViseView>({ type: "vise", repo: build, refresh })
      .then((v) => {
        if (!live.current) return
        setView(v)
        if ((v.busy || v.checking) && tries < 900) timer.current = setTimeout(() => ask(false, v.build, tries + 1), 700)
      })
      .catch(() => {})
  }, [])
  useEffect(() => {
    live.current = true
    ask(false, repo)
    return () => {
      live.current = false
      clearTimeout(timer.current)
    }
  }, [ask, repo])
  return { view, ask: (refresh: boolean) => ask(refresh, view?.build ?? repo), choose: setRepo }
}

type Vise = ReturnType<typeof useVise>

/** The words for VISE's state on the build shown: one line, as the row and the page show it. */
function viseLine(t: ReturnType<typeof useT>, v: ViseView) {
  return v.managed
    ? t("library.mods.vise.managed")
    : !v.available
      ? t("library.mods.vise.laterOs")
      : !v.build
        ? t("library.mods.vise.noBuild")
        : !v.installed
          ? v.blocked ?? (v.latest ? t("library.mods.vise.missingVersion", { version: v.latest }) : t("library.mods.vise.missing"))
          : v.missing
            ? t("library.mods.vise.gone")
            : v.updated_from
              ? t("library.mods.vise.updated", { version: v.version ?? "" })
              : v.latest
                ? t("library.mods.vise.next", { version: v.version ?? "", latest: v.latest })
                : v.on
                  ? t("library.mods.vise.on", { version: v.version ?? "" })
                  : t("library.mods.vise.off", { version: v.version ?? "" })
}

/**
 * The Mods tab's last row: "Script mods (VISE)" and its state in one line, a drill-in to the VISE
 * page. On a build Vice Mods VI manages (set up there, or vm6's VISE Menu package in its
 * folders) it only says so: script mods are managed there, and the two never run together.
 */
export function ViseRow({ vise, onOpen }: { vise: Vise; onOpen(): void }) {
  const t = useT()
  const v = vise.view
  if (!v) return null
  const line = viseLine(t, v)
  // Nothing to do on a managed build, unless the launcher's own VISE is still to remove there
  // or another build can be picked.
  const opens = v.available && !!v.build && (!v.managed || v.installed || v.builds.length > 1)
  const body = (
    <div className="flex min-h-16 items-center gap-6 py-[18px]">
      <div className="min-w-0 flex-1">
        <p className="text-body text-fg">{t("library.mods.vise.row")}</p>
        <p className="mt-0.5 text-secondary text-fg-3">{line}</p>
      </div>
      {opens && <ChevronRight className="size-4 shrink-0 text-fg-4 group-hover:text-fg" aria-hidden />}
    </div>
  )
  return (
    <section aria-label={t("library.mods.vise.row")} className="border-y border-line">
      {opens ? (
        <button type="button" onClick={onOpen} className="group block w-full cursor-pointer text-start">
          {body}
        </button>
      ) : (
        body
      )}
    </section>
  )
}

/**
 * VISE (src-tauri/src/vise.rs), behind the Mods tab's last row: the script extender that loads
 * plugins, Luau scripts and loose files, beside one build's program. Install, on or off, Remove;
 * it updates by itself before Play. Then its mods (vise_mods.rs), each from a GitHub repository:
 * on or off, an update when one is out, Remove, and "Add a mod from GitHub". Flat rows, as
 * Settings' rows are. On a build Vice Mods VI manages, only the line saying so (and Remove, when
 * the launcher's VISE is still there).
 */
export function ViseSection({ vise, back }: { vise: Vise; back(): void }) {
  const t = useT()
  const v = vise.view
  const [adding, setAdding] = useState(false)
  const [removing, setRemoving] = useState(false)
  if (!v) return <div className="h-[72px] border-b border-line" aria-hidden />
  const repo = v.build
  const working = !!v.busy
  const send = (action: Action) => void run(action).then(() => vise.ask(false))
  const line = viseLine(t, v)
  const buildName = v.builds.find((b) => b.repo === repo)?.name ?? repo ?? ""

  return (
    <section aria-labelledby="vise-title" className="pb-5">
      <button type="button" onClick={back} className="mb-4 flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
        <ChevronLeft className="size-4" /> {t("common.back")}
      </button>
      <div className="flex items-start justify-between gap-6">
        <div className="min-w-0">
          <h3 id="vise-title" className="text-body font-semibold text-fg">
            {t("library.mods.vise.row")}
          </h3>
          <p className="mt-0.5 text-secondary text-fg-3">{line}</p>
          {v.installed && v.mnk_off && <p className="mt-0.5 text-caption text-fg-4">{t("library.mods.vise.mnkOff")}</p>}
          {v.installed && v.blocked && !v.managed && <p className="mt-1 text-secondary text-warn">{v.blocked}</p>}
        </div>
        {v.available && repo && (
          <div className="flex shrink-0 items-center gap-3">
            {v.builds.length > 1 && (
              <Select
                value={repo}
                options={v.builds.map((b) => ({ value: b.repo, label: b.name }))}
                onChange={(build) => vise.choose(build)}
                label={t("library.mods.vise.build")}
                disabled={working}
              />
            )}
            {v.managed ? (
              v.installed && (
                <Button size="sm" variant="ghost" disabled={working} onClick={() => setRemoving(true)}>
                  {t("library.mods.vise.remove")}
                </Button>
              )
            ) : !v.installed ? (
              !v.blocked && (
                <Button size="sm" disabled={working} onClick={() => send({ type: "vise_install", repo })}>
                  {t("library.mods.vise.install")}
                </Button>
              )
            ) : (
              <>
                <Tooltip label={t("library.mods.vise.remove")}>
                  <Button size="icon-sm" variant="ghost" aria-label={t("library.mods.vise.remove")} disabled={working} onClick={() => setRemoving(true)}>
                    <Trash2 />
                  </Button>
                </Tooltip>
                <Switch
                  checked={v.on}
                  disabled={working || v.missing}
                  onCheckedChange={(on) => send({ type: "vise_set_on", repo, on })}
                  aria-label={t("library.mods.vise.title")}
                />
              </>
            )}
          </div>
        )}
      </div>

      {v.busy ? (
        <p className="mt-3 flex items-center gap-2 text-secondary text-fg-3">
          <Spinner className="size-3.5" />
          {v.busy}
        </p>
      ) : v.error ? (
        <p role="alert" className="mt-3 text-secondary text-bad">
          {v.error}
        </p>
      ) : v.notice ? (
        <p className="mt-3 text-secondary text-fg-2">{v.notice}</p>
      ) : null}

      {v.installed && !v.managed && repo && (
        <div className="mt-4">
          {v.mods.length === 0 ? (
            <p className="text-secondary text-fg-3">{t("library.mods.vise.noMods")}</p>
          ) : (
            <ul className="divide-y divide-line border-y border-line">
              {v.mods.map((m) => (
                <ModRow key={m.id} mod={m} repo={repo} disabled={working} send={send} />
              ))}
            </ul>
          )}
          <div className="mt-3 flex items-center gap-3">
            <Button size="sm" variant="ghost" className="-ms-3" disabled={working} onClick={() => setAdding(true)}>
              <Plus /> {t("library.mods.vise.add")}
            </Button>
            {v.checking && <span className="text-caption text-fg-4">{t("library.mods.vise.checking")}</span>}
          </div>
        </div>
      )}

      {(adding || v.choose) && repo && (
        <AddDialog
          view={v}
          repo={repo}
          onClose={() => {
            setAdding(false)
            if (v.choose) send({ type: "vise_dismiss", repo })
          }}
          onAdd={(source, asset) => {
            setAdding(false)
            send({ type: "vise_mod_add", repo, source, asset })
          }}
        />
      )}
      {removing && repo && (
        <Dialog
          open
          onOpenChange={(o) => !o && setRemoving(false)}
          title={t("library.mods.vise.removeTitle", { build: buildName })}
          description={t("library.mods.vise.removeBody")}
          footer={
            <>
              <Button
                variant="danger"
                onClick={() => {
                  setRemoving(false)
                  send({ type: "vise_remove", repo })
                }}
              >
                {t("library.mods.vise.remove")}
              </Button>
              <Button variant="ghost" onClick={() => setRemoving(false)}>
                {t("common.cancel")}
              </Button>
            </>
          }
        />
      )}
    </section>
  )
}

/** A mod: its name, where it comes from, its version, an update when one is out, on or off, Remove. */
function ModRow({ mod: m, repo, disabled, send }: { mod: ViseMod; repo: string; disabled: boolean; send(action: Action): void }) {
  const t = useT()
  const [updating, setUpdating] = useState(false)
  return (
    <li className="flex min-h-14 items-center justify-between gap-6 py-3">
      <div className="min-w-0">
        <p className={cn("truncate text-body", m.on ? "text-fg" : "text-fg-3")}>{m.name}</p>
        <p className="mt-0.5 flex min-w-0 items-center gap-1.5 text-caption text-fg-3">
          <button type="button" className="truncate hover:text-fg-2" onClick={() => openLink(m.page)}>
            <span dir="ltr">{m.source}</span>
          </button>
          <span aria-hidden>·</span>
          <span dir="ltr" className="shrink-0 font-mono text-fg-4">
            {m.version}
          </span>
          {m.update && (
            <>
              <span aria-hidden>·</span>
              <span className="shrink-0 text-fg-2">{t("library.mods.vise.updateAvailable", { version: m.update })}</span>
            </>
          )}
        </p>
      </div>
      <div className="flex shrink-0 items-center gap-3">
        {m.update && (
          <Button size="sm" variant="ghost" disabled={disabled} onClick={() => setUpdating(true)}>
            {t("library.mods.vise.update")}
          </Button>
        )}
        <Tooltip label={t("library.mods.vise.removeMod", { name: m.name })}>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={t("library.mods.vise.removeMod", { name: m.name })}
            disabled={disabled}
            onClick={() => send({ type: "vise_mod_remove", repo, id: m.id })}
          >
            <Trash2 />
          </Button>
        </Tooltip>
        <Switch
          checked={m.on}
          disabled={disabled}
          onCheckedChange={(on) => send({ type: "vise_mod_set_on", repo, id: m.id, on })}
          aria-label={t("library.mods.vise.modOn", { name: m.name })}
        />
      </div>
      {updating && m.update && (
        <Dialog
          open
          onOpenChange={(o) => !o && setUpdating(false)}
          title={t("library.mods.vise.updateTitle", { name: m.name, version: m.update })}
          description={t("library.mods.vise.updateBody", { source: m.source })}
          footer={
            <>
              <Button
                variant="primary"
                onClick={() => {
                  setUpdating(false)
                  send({ type: "vise_mod_update", repo, id: m.id })
                }}
              >
                {t("library.mods.vise.update")}
              </Button>
              <Button variant="ghost" onClick={() => setUpdating(false)}>
                {t("common.cancel")}
              </Button>
            </>
          }
        />
      )}
    </li>
  )
}

/**
 * "Add a mod from GitHub": the repository, the one warning about .asi mods, then Add. When
 * several files of its release fit, the same dialog asks which one, once.
 */
function AddDialog({ view, repo, onClose, onAdd }: { view: ViseView; repo: string; onClose(): void; onAdd(source: string, asset: string | null): void }) {
  const t = useT()
  const [source, setSource] = useState("")
  const choose = view.choose?.build === repo ? view.choose : null
  const [asset, setAsset] = useState<string | null>(null)
  const picked = choose ? (asset ?? choose.names[0] ?? null) : null
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("library.mods.vise.addTitle")}
      description={choose ? t("library.mods.vise.choose", { source: choose.source, version: choose.version }) : t("library.mods.vise.addBody")}
      footer={
        <>
          <Button
            variant="primary"
            disabled={choose ? !picked : !source.trim()}
            onClick={() => (choose ? onAdd(choose.source, picked) : onAdd(source.trim(), null))}
          >
            {t("library.mods.vise.addButton")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      {choose ? (
        <ul role="radiogroup" aria-label={t("library.mods.vise.addTitle")} className="divide-y divide-line border-y border-line">
          {choose.names.map((name) => (
            <li key={name}>
              <button
                type="button"
                role="radio"
                aria-checked={picked === name}
                className={cn(
                  "flex h-10 w-full items-center px-1 text-start font-mono text-secondary transition-colors duration-150",
                  picked === name ? "text-fg" : "text-fg-3 hover:text-fg-2",
                )}
                onClick={() => setAsset(name)}
              >
                <span dir="ltr" className="truncate">
                  {name}
                </span>
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault()
            if (source.trim()) onAdd(source.trim(), null)
          }}
        >
          <label className="text-secondary text-fg-2" htmlFor="vise-source">
            {t("library.mods.vise.addField")}
          </label>
          <Input
            id="vise-source"
            dir="ltr"
            autoFocus
            className="mt-1.5"
            value={source}
            placeholder={t("library.mods.vise.addPlaceholder")}
            onChange={(e) => setSource(e.target.value)}
          />
        </form>
      )}
      <p className="mt-4 text-secondary text-fg-3">{t("library.mods.vise.addWarning")}</p>
    </Dialog>
  )
}
