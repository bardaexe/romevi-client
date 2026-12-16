// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertTriangle, Check, ExternalLink } from "lucide-react"
import { applyAdvice } from "@/api/launch"
import { openLink } from "@/api/links"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { OverviewMods } from "@/features/mods/vicemods"
import { useT } from "@/i18n"
import { shortCommit } from "@/lib/format"
import { leadSentence } from "@/lib/lead-sentence"
import type { Project } from "@/lib/types"
import { run } from "@/state/refresh"
import { useAlias } from "@/state/snapshot"
import { useStore } from "@/state/store"
import { ActivityFeedSection, ActivityGroup } from "./activity-feed"
import { ProjectUpdateCard } from "./update-notes"
import { YourPc } from "./your-pc"

/** "Build 12" for the game client's numbered builds, "Version 0.1.18" for the rest. */
function versionLine(t: ReturnType<typeof useT>, version: string) {
  return /^\d+$/.test(version) ? t("library.details.build", { version }) : t("library.details.version", { version })
}

export function OverviewTab({ project }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const busy = useStore((s) => s.snap?.job.running) || !!project.build_job?.running
  // Mods and where a build came from are for developers: players get ROME VI's own builds.
  const developer = useStore((s) => !!s.snap?.settings.developer.on)
  const alias = useAlias()(project)
  const built = shortCommit(project.built)
  return (
    <div className="grid gap-12 xl:grid-cols-[minmax(0,1fr)_340px]">
      <div className="min-w-0 space-y-8">
        {project.update && <ProjectUpdateCard key={JSON.stringify([project.repo, project.branch, project.built, project.update])} project={project} />}
        {project.custom && project.kind === "git" && (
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
              : aboutText(project.summary) ||
                (project.kind === "zip" ? t("library.overview.aboutZip") : project.kind === "local" ? t("library.overview.aboutLocal") : t("library.overview.aboutNone"))}
          </p>
        </section>
        {!screenshot && project.highlights.length > 0 && (
          <List title={t("library.overview.works")} items={project.highlights} mark={<Check className="size-4 text-fg-3" strokeWidth={2.25} />} />
        )}
        {!screenshot && project.blockers.length > 0 && <List title={t("library.overview.issues")} items={project.blockers} mark={<span className="size-1.5 rounded-full bg-fg-4" />} />}
        {!screenshot && project.advice.length > 0 && <AdviceList project={project} disabled={!!busy} />}
        <ActivityFeedSection project={project} />
      </div>
      <div className="grid content-start gap-8 lg:grid-cols-2 xl:grid-cols-1">
        <YourPc project={project} />
        <ActivityGroup project={project} />
        {developer && <OverviewMods project={project} />}
        <Group title={t("library.details.title")}>
          {developer && (
            <Row
              label={t("library.details.source")}
              hint={project.kind === "zip" ? t("library.details.sourceZip") : project.custom ? t("library.hero.addedByLink") : t("library.details.sourceLibrary")}
            >
              {project.listing.url && !screenshot && (
                <Button size="icon-sm" variant="ghost" aria-label={t("library.details.openActivity")} onClick={() => openLink(project.listing.url!)}>
                  <ExternalLink />
                </Button>
              )}
            </Row>
          )}
          {developer && project.release && (
            <Row
              label={t("library.details.installedFrom")}
              hint={
                <span className="break-all">
                  {project.release.source
                    ? t("library.details.download", { host: project.release.source.host, file: project.release.asset })
                    : t(project.release.kind === "repo" ? "library.details.repoFiles" : "library.details.release", { file: project.release.asset })}
                </span>
              }
            />
          )}
          {developer && project.kind === "git" && (
            <Row label={t("library.details.repository")} hint={<span className="break-all">{screenshot ? alias.repo : project.repo}</span>}>
              {project.web_url && !screenshot && (
                <Button size="icon-sm" variant="ghost" aria-label={t("library.hero.openRepo")} onClick={() => openLink(project.web_url!)}>
                  <ExternalLink />
                </Button>
              )}
            </Row>
          )}
          <Row
            label={t("library.details.installed")}
            hint={
              !project.installed
                ? t("library.details.notYet")
                : project.release && project.release.kind !== "repo" && !screenshot
                  ? versionLine(t, project.release.tag)
                  : project.kind === "git" && !screenshot
                  ? built
                    ? versionLine(t, built)
                    : t("library.details.versionUnknown")
                  : t("library.details.installedYes")
            }
          />
          {project.activity && <Row label={t("library.details.updated")} hint={project.activity.updated_when} />}
          {project.activity?.last_run && <Row label={t("library.details.lastPlayed")} hint={project.activity.last_run} />}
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
function AdviceList({ project, disabled }: { project: Project; disabled: boolean }) {
  const t = useT()
  return (
    <section>
      <h3 className="text-lead font-semibold text-fg">{t("library.advice.title")}</h3>
      <ul className="mt-3 max-w-[68ch] space-y-3" data-selectable>
        {project.advice.map((advice) => (
          <li key={advice.id} className="flex flex-wrap items-start gap-3 rounded-lg border border-line bg-fill-1 px-4 py-3">
            <div className="min-w-0 flex-1 space-y-1">
              <p className="text-body font-medium text-fg">{advice.summary}</p>
              <p className="text-caption text-fg-3">
                {advice.recommended ? t("library.advice.recommended") : t("library.advice.possible")} · <span className="font-mono">{advice.switch}</span>
              </p>
              <p className="text-caption text-fg-3">{t("library.advice.source", { source: advice.source })}</p>
            </div>
            <Button size="sm" variant="ghost" disabled={disabled} onClick={() => void run(applyAdvice(project.repo, advice.id))}>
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
