// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { AlertCircle, CheckCircle2, Copy, Download, Square, Trash2, Wrench } from "lucide-react"
import { memo, useEffect, useMemo, useRef, useState } from "react"
import { toast } from "sonner"
import { copyText } from "@/api/clipboard"
import { saveFile } from "@/api/dialogs"
import { clearShaderCache, exportLog, fixProject, getDiagnosticSummary, prepareReport, sendReport } from "@/api/fix"
import { stopJob } from "@/api/library"
import { openUrl } from "@/api/links"
import { jobLog } from "@/api/snapshot"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Textarea } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { SessionReports } from "@/features/bench/session-report"
import { useT } from "@/i18n"
import type { Project, ReportView } from "@/lib/types"
import { run } from "@/state/refresh"
import { useStore } from "@/state/store"

/** The most log lines the Activity tab keeps; older ones drop off its top. */
const MAX_LOG_LINES = 4000

/**
 * After a failed job: a report to ROME VI support on the portal (a bug ticket, read here first
 * and sent only with Send), or for a project on GitHub, an issue with the log filled in.
 */
function ReportBar({ project }: { project: Project }) {
  const t = useT()
  const [busy, setBusy] = useState(false)
  const [reading, setReading] = useState<ReportView | null>(null)
  const fetchReport = async () => {
    setBusy(true)
    try {
      return await run(prepareReport(project.repo))
    } finally {
      setBusy(false)
    }
  }
  /**
   * The link holds the end of the log only (a long link opened Documents on Windows, #104):
   * the full report goes on the clipboard first, to paste into the issue.
   */
  const reportOnGitHub = async () => {
    const report = await fetchReport()
    const link = report?.build_url
    if (!report || !link) return
    const copied = await copyText(report.text).then(() => true, () => false)
    try {
      await openUrl(link)
      if (copied) toast.success(t("library.report.opened"))
    } catch (error) {
      toast.error(String(error))
    }
  }
  return (
    <div className="space-y-2 rounded-lg border border-line bg-fill-1 p-3">
      <p className="text-caption text-fg-2">{t("library.report.text")}</p>
      <div className="flex flex-wrap gap-2">
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          onClick={async () => {
            const report = await fetchReport()
            if (report) setReading(report)
          }}
        >
          {t("library.report.to", { name: "ROME VI" })}
        </Button>
        {project.repo.split("/").length === 2 && !project.repo.includes("://") && (
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => void reportOnGitHub()}>
            {t("library.report.to", { name: project.name })}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          onClick={async () => {
            const report = await fetchReport()
            if (report) void copyText(report.text).then(() => toast.success(t("library.report.copied")))
          }}
        >
          <Copy /> {t("library.report.copy")}
        </Button>
      </div>
      {reading && <SendReport project={project} report={reading} onClose={() => setReading(null)} />}
    </div>
  )
}

/** The report as ROME VI support will get it, with room for the player's own words; Send sends it. */
function SendReport({ project, report, onClose }: { project: Project; report: ReportView; onClose(): void }) {
  const t = useT()
  const [note, setNote] = useState("")
  const [sending, setSending] = useState(false)
  const send = async () => {
    setSending(true)
    const sent = await run(sendReport(project.repo, note))
    setSending(false)
    if (!sent) return
    onClose()
    toast.success(t("library.report.sent", { number: sent.number }), {
      action: { label: t("library.report.openTicket"), onClick: () => void openUrl(sent.url) },
    })
  }
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && !sending && onClose()}
      eyebrow={project.name}
      title={t("library.report.sendTitle")}
      description={t("library.report.sendBody")}
      className="w-[min(640px,calc(100vw-48px))]"
      footer={
        <>
          <Button variant="primary" disabled={sending} onClick={() => void send()}>
            {t("library.report.send")}
          </Button>
          <Button variant="ghost" disabled={sending} onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <label className="block text-caption font-medium text-fg-2" htmlFor="report-note">
        {t("library.report.note")}
      </label>
      <Textarea
        id="report-note"
        className="mt-1.5"
        value={note}
        maxLength={1000}
        spellCheck
        placeholder={t("library.report.notePlaceholder")}
        onChange={(e) => setNote(e.target.value)}
      />
      <p className="mt-4 text-caption font-medium text-fg-2">{t("library.report.attached")}</p>
      <pre className="mt-1.5 max-h-64 overflow-auto rounded-md border border-line bg-fill-1 p-3 font-mono text-[11px] leading-4 whitespace-pre-wrap text-fg-2 select-text">
        {report.ticket}
      </pre>
    </Dialog>
  )
}

/** Lines per block of the log on screen. */
const BLOCK = 200

/**
 * The log in blocks of BLOCK lines, numbered by where they are in the whole log. A new line
 * changes only the last block, so the browser lays out a few hundred lines again, not all of
 * them (up to 4000, 20 times a second while a build prints); old lines falling off the top
 * change only the first.
 */
function blocks(start: number, lines: string[]) {
  const out: { key: number; text: string }[] = []
  for (let i = 0; i < lines.length; ) {
    const key = Math.floor((start + i) / BLOCK)
    const end = Math.min(lines.length, (key + 1) * BLOCK - start)
    const text = lines.slice(i, end).join("\n")
    // A line feed at the end of a block draws no line: a blank last line keeps its place with a zero-width space.
    out.push({ key, text: lines[end - 1] === "" ? text + "\u200b" : text })
    i = end
  }
  return out
}

const LogBlock = memo(function LogBlock({ text }: { text: string }) {
  return <div>{text}</div>
})

/** The project's job and its log. `readOnly`: only to read and copy, as the overlay in the game shows it. */
export function ActivityTab({ project, readOnly = false }: { project: Project; readOnly?: boolean }) {
  const t = useT()
  // This project's job; other projects' jobs draw nothing here.
  const job = useStore((s) => project.build_job ?? (s.snap!.job.repo === project.repo ? s.snap!.job : null))
  const anyBusy = useStore((s) => s.snap!.job.running || s.snap!.active_builds > 0)
  // The log's length lives apart from the snapshot (store.ts), so only this follows each new line.
  const logLines = useStore((s) => (job ? (s.logs[project.build_job ? project.repo : ""] ?? 0) : 0))
  const logKey = `${project.repo}:${job?.generation ?? 0}`
  // The lines on screen, and where the first of them is in the whole log.
  const [log, setLog] = useState<{ start: number; lines: string[] }>({ start: 0, lines: [] })
  const lines = log.lines
  const shown = useMemo(() => blocks(log.start, log.lines), [log])
  const [omitted, setOmitted] = useState(0)
  const box = useRef<HTMLPreElement>(null)
  const stick = useRef(true)
  const have = useRef({ key: "", count: 0 })
  useEffect(() => {
    if (have.current.key !== logKey || logLines < have.current.count) {
      have.current = { key: logKey, count: 0 }
      setLog({ start: 0, lines: [] })
      setOmitted(0)
    }
    if (logLines === have.current.count) return
    let cancelled = false
    void jobLog(have.current.count, project.repo).then((view) => {
      if (cancelled) return
      have.current.count = view.from + view.lines.length
      setOmitted(view.omitted)
      const end = view.from + view.lines.length
      setLog((old) => {
        const kept = [...(view.from === 0 ? [] : old.lines), ...view.lines].slice(-MAX_LOG_LINES)
        return { start: end - kept.length, lines: kept }
      })
    })
    return () => { cancelled = true }
  }, [logLines, logKey, project.repo])
  useEffect(() => {
    if (stick.current && box.current) box.current.scrollTop = box.current.scrollHeight
  }, [lines])
  const status = job?.stage || t("library.activity.nothing")
  return (
    <div className="space-y-4">
      {project.activity?.warm_up && <p className="text-caption text-fg-3">{t("library.activity.warmUp")}</p>}
      <div className="flex items-center gap-3">
        {job?.running ? <Spinner className="text-accent-fg" /> : job?.failed ? <AlertCircle className="size-4 text-bad" /> : job?.stage ? <CheckCircle2 className="size-4 text-ok" /> : null}
        <p className={job?.failed ? "text-body text-bad" : "text-body text-fg-2"}>{status}</p>
        <div className="ms-auto flex gap-1">
          {!readOnly && !anyBusy && project.installed && (
            <Button size="sm" variant="ghost" title={t("library.activity.fixTitle")} onClick={() => void run(fixProject(project.repo))}>
              <Wrench /> {t("library.fix")}
            </Button>
          )}
          {!readOnly && !anyBusy && project.installed && (
            <Button size="sm" variant="ghost" title={t("library.activity.clearCacheTitle")} onClick={() => void run(clearShaderCache(project.repo))}>
              <Trash2 /> {t("library.activity.clearCache")}
            </Button>
          )}
          {!readOnly && job?.stoppable && (
            <Button size="sm" variant="danger" onClick={() => void run(stopJob())}><Square /> {t("library.action.stop")}</Button>
          )}
          <Button size="sm" variant="ghost" disabled={!lines.length} onClick={() => void copyText(lines.join("\n")).then(() => toast.success(t("library.activity.logCopied")))}><Copy /> {t("common.copy")}</Button>
          {!readOnly && <Button
            size="sm"
            variant="ghost"
            title={t("library.activity.summaryTitle")}
            onClick={async () => {
              const text = await run(getDiagnosticSummary(project.repo))
              if (text) void copyText(text).then(() => toast.success(t("library.activity.summaryCopied")))
            }}
          >
            <Copy /> {t("library.activity.summary")}
          </Button>}
          {!readOnly && <Button
            size="sm"
            variant="ghost"
            disabled={!lines.length}
            onClick={async () => {
              // i18n-ignore: the file's default name
              const path = await saveFile(t("library.activity.exportTitle"), "romevi.log", [{ name: t("library.activity.exportFilter"), extensions: ["log", "txt"] }])
              if (path) void run(exportLog(path, project.repo), t("library.activity.exported"))
            }}
          >
            <Download /> {t("library.activity.export")}
          </Button>}
        </div>
      </div>
      {!readOnly && job?.failed && !job.running && <ReportBar project={project} />}
      {omitted > 0 && <p className="text-caption text-fg-3">{t("library.activity.omitted", { count: omitted })}</p>}
      {!readOnly && <p className="text-caption text-fg-3">{t("library.activity.fixExplain")}</p>}
      <pre
        ref={box}
        data-selectable
        onScroll={(event) => {
          const list = event.currentTarget
          stick.current = list.scrollHeight - list.scrollTop - list.clientHeight < 24
        }}
        className="h-[420px] overflow-auto rounded-lg border border-line bg-black/35 p-4 font-mono text-caption leading-5 whitespace-pre-wrap text-fg-2"
      >
        {lines.length ? shown.map((b) => <LogBlock key={b.key} text={b.text} />) : <span className="text-fg-4" dir="auto">{t("library.activity.empty")}</span>}
      </pre>
      {!readOnly && <SessionReports project={project} />}
    </div>
  )
}
