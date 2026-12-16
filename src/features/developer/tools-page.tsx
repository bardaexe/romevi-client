// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react"
import { ExternalLink } from "lucide-react"
import { installDevTool, openDevToolPage } from "@/api/developer"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { formatList, useT } from "@/i18n"
import type { DevToolView } from "@/lib/types"
import { run } from "@/state/refresh"
import { useDeveloper } from "@/state/snapshot"

export const isInstalled = (tool: DevToolView) => tool.found || tool.install?.state === "done"

/** Recommended tools that are missing, one line for the installed ones, and the optional ones on request. */
export function ToolsPage() {
  const t = useT()
  const tools = useDeveloper().tools
  const [showOptional, setShowOptional] = useState(false)
  const recommended = tools.filter((x) => x.tier === "recommended")
  const optional = tools.filter((x) => x.tier === "optional")
  const missing = recommended.filter((x) => !isInstalled(x))
  const have = tools.filter(isInstalled)
  return (
    <>
      <Group title={t("settings.developer.tools.recommended")} description={t("settings.developer.tools.recommendedHint")}>
        {missing.map((tool) => (
          <ToolRow key={tool.id} tool={tool} />
        ))}
        {have.length > 0 && <Row label={t("settings.developer.tools.installed")} hint={formatList(have.map((x) => x.name))} />}
      </Group>
      <Group
        title={t("settings.developer.tools.optional")}
        description={t("settings.developer.tools.optionalHint")}
        action={
          <Button size="sm" variant="ghost" onClick={() => setShowOptional((v) => !v)}>
            {showOptional ? t("settings.developer.tools.hide") : t("settings.developer.tools.show", { count: optional.filter((x) => !isInstalled(x)).length })}
          </Button>
        }
      >
        {showOptional && optional.filter((x) => !isInstalled(x)).map((tool) => <ToolRow key={tool.id} tool={tool} />)}
      </Group>
    </>
  )
}

function ToolRow({ tool }: { tool: DevToolView }) {
  const t = useT()
  const install = tool.install
  const why = t(`settings.developer.tools.${tool.id}` as "settings.developer.tools.node")
  const hint =
    install?.state === "failed" ? (
      <>
        {why}
        <br />
        <span className="text-bad">{t("settings.developer.tools.failed", { error: install.error })}</span>
      </>
    ) : install?.state === "done" ? (
      <>
        {why}
        <br />
        {t("settings.developer.tools.justInstalled")}
      </>
    ) : (
      why
    )
  const page = (
    <Button size="sm" variant="ghost" onClick={() => void run(openDevToolPage(tool.id))} aria-label={t("settings.developer.tools.page")}>
      <ExternalLink />
    </Button>
  )
  return (
    <Row label={tool.name} hint={hint}>
      {page}
      {install?.state === "running" ? (
        <span className="flex items-center gap-2 text-secondary text-fg-3">
          <Spinner /> {t("settings.developer.tools.installing")}
        </span>
      ) : tool.found || install?.state === "done" ? (
        <span className="text-secondary text-fg-3">{t("settings.developer.tools.installed")}</span>
      ) : tool.installable ? (
        <Button size="sm" onClick={() => void run(installDevTool(tool.id))}>
          {t("settings.developer.tools.install")}
        </Button>
      ) : null}
    </Row>
  )
}
