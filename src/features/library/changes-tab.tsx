import { useState } from "react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { isRtl, useLocale, useT } from "@/i18n"
import { openUrl } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { Project } from "@/lib/types"
import { githubVersionLinks } from "@/lib/version-links"
import { VersionsList } from "./versions-list"

export function ChangesTab({ project: p }: { project: Project }) {
  const t = useT()
  const rtl = isRtl(useLocale())
  const mono = (hasValue: boolean) => (hasValue || !rtl ? "break-all font-mono" : "break-all")
  const busy = useStore((s) => !!s.snap?.job.running || (s.snap?.active_builds ?? 0) > 0)
  const [confirm, setConfirm] = useState(false)
  const links = p.kind === "git" && !p.listing.nuked ? githubVersionLinks(p.web_url, p.built, p.update) : null
  const value = (sha: string | null) => sha || t("library.details.versionUnknown")
  const browse = (url: string) => void openUrl(url).catch((error) => toast.error(String(error)))
  return (
    <section className="max-w-[760px] space-y-4">
      <h2 className="font-semibold">{t("library.tabs.changes")}</h2>
      <dl className="space-y-3 rounded-xl border border-line p-4 text-body">
        <div><dt className="text-fg-3">{t("library.changes.installed")}</dt><dd className={mono(!!p.built)}>{value(p.built)}</dd></div>
        <div><dt className="text-fg-3">{t("library.changes.available")}</dt><dd className={mono(!!p.update)}>{p.update ? value(p.update) : t("library.changes.noUpdate")}</dd></div>
        <div><dt className="text-fg-3">{t("library.changes.previous")}</dt><dd className={mono(p.previous_build !== null)}>{p.previous_build === null ? "—" : value(p.previous_build)}</dd></div>
      </dl>
      <div className="flex flex-wrap gap-2">
        {p.kind === "git" && !p.listing.nuked && <Button disabled={p.checking || busy} onClick={() => void run({ type: "check_repo", repo: p.repo })}>{t("library.menu.checkUpdates")}</Button>}
        {links?.compare && <Button onClick={() => browse(links.compare!)}>{t("library.changes.compare")}</Button>}
        {links && <Button variant="ghost" onClick={() => browse(links.releases)}>{t("library.changes.releases")}</Button>}
        {p.kind === "git" && p.previous_build !== null && <Button variant="ghost" disabled={busy} onClick={() => setConfirm(true)}>{t("library.note.restore")}</Button>}
      </div>
      <p className="text-caption text-fg-3">{t("library.changes.hint")}</p>
      <VersionsList project={p} />
      <Dialog open={confirm} onOpenChange={setConfirm} title={t("library.changes.confirm")} description={t("library.changes.restoreHint")} footer={
        <>
          <Button variant="primary" disabled={busy} onClick={() => { setConfirm(false); void run({ type: "rollback", repo: p.repo }) }}>{t("common.confirm")}</Button>
          <Button variant="ghost" onClick={() => setConfirm(false)}>{t("common.cancel")}</Button>
        </>
      } />
    </section>
  )
}
