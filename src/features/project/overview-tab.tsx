// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, Check, ExternalLink } from "lucide-react"
import { applyAdvice } from "@/api/launch"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { useT } from "@/i18n"
import { shortCommit } from "@/lib/format"
import { ActivityFeedSection, ActivityGroup } from "./activity-feed"
import { leadSentence } from "@/lib/lead-sentence"
import { ProjectUpdateCard } from "./update-notes"
import { OverviewMods } from "@/features/mods/vicemods"
import { run } from "@/state/refresh"
import { useAlias } from "@/state/snapshot"
import { useStore } from "@/state/store"
import type { Project } from "@/lib/types"
import { YourPc } from "./your-pc"

/** "Build 12" for the game client's numbered builds, "Version 0.1.18" for the rest. */
function versionLine(t: ReturnType<typeof useT>, version: string) {
  return /^\d+$/.test(version) ? t("library.details.build", { version }) : t("library.details.version", { version })
}

export function OverviewTab({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const busy = useStore((s) => s.snap?.job.running) || !!p.build_job?.running
  // Mods and where a build came from are for developers: players get ROME VI's own builds.
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  const alias = useAlias()(p)
  const built = shortCommit(p.built)
  return (
    <div className="grid gap-12 xl:grid-cols-[minmax(0,1fr)_340px]">
      <div className="min-w-0 space-y-8">
        {p.update && <ProjectUpdateCard key={JSON.stringify([p.repo, p.branch, p.built, p.update])} project={p} />}
        {p.custom && p.kind === "git" && (
          <div className="flex items-start gap-3 rounded-lg border border-line bg-fill-1 px-4 py-3">
            <AlertTriangle className="mt-0.5 size-4 shrink-0 text-warn" />
            <p className="text-body text-fg-2">{t("library.overview.linkWarning")}</p>
          </div>
        )}
        <section>
          <h2 className="font-display text-section font-semibold tracking-[-0.01em] text-fg">{t("library.overview.about")}</h2>
          <p className="mt-3 max-w-[68ch] text-lead text-fg-2" data-selectable dir="auto">
            {screenshot
              ? t("library.overview.descriptionHidden")
              : aboutText(p.summary) ||
                (p.kind === "zip" ? t("library.overview.aboutZip") : p.kind === "local" ? t("library.overview.aboutLocal") : t("library.overview.aboutNone"))}
          </p>
        </section>
        {!screenshot && p.highlights.length > 0 && (
          <List title={t("library.overview.works")} items={p.highlights} mark={<Check className="size-4 text-fg-3" strokeWidth={2.25} />} />
        )}
        {!screenshot && p.blockers.length > 0 && <List title={t("library.overview.issues")} items={p.blockers} mark={<span className="size-1.5 rounded-full bg-fg-4" />} />}
        {!screenshot && p.advice.length > 0 && <AdviceList project={p} disabled={!!busy} />}
        <ActivityFeedSection project={p} />
      </div>
      <div className="grid content-start gap-8 lg:grid-cols-2 xl:grid-cols-1">
        <YourPc project={p} />
        <ActivityGroup project={p} />
        {developer && <OverviewMods project={p} />}
        <Group title={t("library.details.title")}>
          {developer && (
            <Row
              label={t("library.details.source")}
              hint={p.kind === "zip" ? t("library.details.sourceZip") : p.custom ? t("library.hero.addedByLink") : t("library.details.sourceLibrary")}
            >
              {p.listing.url && !screenshot && (
                <Button size="icon-sm" variant="ghost" aria-label={t("library.details.openActivity")} onClick={() => openLink(p.listing.url!)}>
                  <ExternalLink />
                </Button>
              )}
            </Row>
          )}
          {developer && p.release && (
            <Row
              label={t("library.details.installedFrom")}
              hint={
                <span className="break-all">
                  {p.release.source
                    ? t("library.details.download", { host: p.release.source.host, file: p.release.asset })
                    : t(p.release.kind === "repo" ? "library.details.repoFiles" : "library.details.release", { file: p.release.asset })}
                </span>
              }
            />
          )}
          {developer && p.kind === "git" && (
            <Row label={t("library.details.repository")} hint={<span className="break-all">{screenshot ? alias.repo : p.repo}</span>}>
              {p.web_url && !screenshot && (
                <Button size="icon-sm" variant="ghost" aria-label={t("library.hero.openRepo")} onClick={() => openLink(p.web_url!)}>
                  <ExternalLink />
                </Button>
              )}
            </Row>
          )}
          <Row
            label={t("library.details.installed")}
            hint={
              !p.installed
                ? t("library.details.notYet")
                : p.release && p.release.kind !== "repo" && !screenshot
                  ? versionLine(t, p.release.tag)
                  : p.kind === "git" && !screenshot
                  ? built
                    ? versionLine(t, built)
                    : t("library.details.versionUnknown")
                  : t("library.details.installedYes")
            }
          />
          {p.activity && <Row label={t("library.details.updated")} hint={p.activity.updated_when} />}
          {p.activity?.last_run && <Row label={t("library.details.lastPlayed")} hint={p.activity.last_run} />}
        </Group>
      </div>
    </div>
  )
}

function List({ title, items, mark }: { title: string; items: string[]; mark: React.ReactNode }) {
  return (
    <section>
      <h3 className="text-lead font-semibold text-fg">{title}</h3>
      <ul className="mt-3 max-w-[68ch] space-y-2" data-selectable>
        {items.map((item) => (
          <li key={item} className="flex gap-3 text-body text-fg-2">
            <span className="grid h-5 w-4 shrink-0 place-items-center">{mark}</span>
            <span className="min-w-0">{item}</span>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** The mark before a check, with its meaning for screen readers. */
/** Possible settings for this PC. Nothing is set until the player presses Apply. */
function AdviceList({ project: p, disabled }: { project: Project; disabled: boolean }) {
  const t = useT()
  return (
    <section>
      <h3 className="text-lead font-semibold text-fg">{t("library.advice.title")}</h3>
      <ul className="mt-3 max-w-[68ch] space-y-3" data-selectable>
        {p.advice.map((a) => (
          <li key={a.id} className="flex flex-wrap items-start gap-3 rounded-lg border border-line bg-fill-1 px-4 py-3">
            <div className="min-w-0 flex-1 space-y-1">
              <p className="text-body font-medium text-fg">{a.summary}</p>
              <p className="text-caption text-fg-3">
                {a.recommended ? t("library.advice.recommended") : t("library.advice.possible")} · <span className="font-mono">{a.switch}</span>
              </p>
              <p className="text-caption text-fg-3">{t("library.advice.source", { source: a.source })}</p>
            </div>
            <Button size="sm" variant="ghost" disabled={disabled} onClick={() => void run(applyAdvice(p.repo, a.id))}>
              {t("library.advice.apply")}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** The summary after the sentence the hero already shows, or all of it when the hero shows none. */
function aboutText(summary: string) {
  const lead = leadSentence(summary)
  const rest = lead ? summary.trim().slice(lead.length).trim() : summary
  return rest || summary
}
