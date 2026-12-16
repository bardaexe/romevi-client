// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import { Check, Copy, LogIn, Send, ShieldCheck } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import { benchSend, prepareBenchShare } from "@/api/bench"
import { copyText } from "@/api/clipboard"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import type { BenchPreview, BenchSent } from "@/lib/types"
import { useAccount } from "@/state/account"
import { run } from "@/state/refresh"
import { useAlias } from "@/state/snapshot"
import { allProjects, useStore } from "@/state/store"
import { sessionWhen } from "./format"
import { useShare } from "./share-store"

const ITEMS = ["build", "pc", "cfg", "fps", "run"] as const

/**
 * "Share this session": the exact payload and what is in it. Share sends it to the ROME VI
 * portal for the signed-in account (bench.rs `send`); nothing is sent before that. Without a
 * sign-in the button signs in first.
 */
export function ShareDialog() {
  const t = useT()
  const target = useShare((s) => s.target)
  const close = useShare((s) => s.close)
  const screenshot = useStore((s) => s.screenshot)
  const project = useStore((s) => (target && s.snap ? allProjects(s.snap).find((p) => p.repo === target.repo) ?? null : null))
  const alias = useAlias()
  const { account, loaded, signingIn, load, signIn } = useAccount()
  const [preview, setPreview] = useState<BenchPreview | null>(null)
  const [sending, setSending] = useState(false)
  const [sent, setSent] = useState<BenchSent | null>(null)
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    if (!loaded) void load()
  }, [loaded, load])

  useEffect(() => {
    setCopied(false)
    setSent(null)
    if (!target) return
    let live = true
    setPreview(null)
    void run(prepareBenchShare(target.repo, target.at)).then((preview) => {
      if (!live) return
      if (!preview) return close()
      setPreview(preview)
    })
    return () => {
      live = false
    }
  }, [target, close])

  if (!target || !project) return null

  const copy = async () => {
    if (!preview) return
    await copyText(preview.payload).then(
      () => setCopied(true),
      (error) => toast.error(String(error)),
    )
  }

  const share = async () => {
    if (!preview) return
    if (!account && !(await signIn())) return
    setSending(true)
    try {
      setSent(await benchSend(preview.payload))
    } catch (error) {
      toast.error(String(error))
    } finally {
      setSending(false)
    }
  }

  const row = sent?.row
  const result = !sent
    ? null
    : !row || row.level === "none"
      ? t("bench.share.sentWaiting")
      : t("bench.share.sentCounted", { gpu: row.gpu, count: row.n })

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && close()}
      className="w-[min(640px,calc(100vw-48px))]"
      title={t("bench.share.title")}
      description={`${alias(project).name} · ${sessionWhen(target.at)}`}
      footer={
        sent ? (
          <Button variant="primary" onClick={close}>
            {t("common.close")}
          </Button>
        ) : (
          <>
            <Button variant="primary" disabled={!preview || sending || signingIn} onClick={() => void share()}>
              {sending || signingIn ? <Spinner className="text-current" /> : account ? <Send /> : <LogIn />}{" "}
              {account ? t("bench.share.send") : t("bench.share.signInAndSend")}
            </Button>
            <Button variant="ghost" onClick={close}>
              {t("common.cancel")}
            </Button>
          </>
        )
      }
    >
      {sent ? (
        <div className="flex gap-3 rounded-lg border border-ok/20 bg-ok/8 px-3.5 py-3">
          <Check className="mt-0.5 size-4 shrink-0 text-ok" aria-hidden />
          <div>
            <p className="text-secondary font-medium text-fg">{sent.replaced ? t("bench.share.replaced") : t("bench.share.sent")}</p>
            <p className="mt-1 text-secondary text-fg-2">{result}</p>
          </div>
        </div>
      ) : (
        <>
          <p className="text-body text-fg-2">{t("bench.share.intro")}</p>
          <div className="mt-4 flex gap-3 rounded-lg border border-line bg-fill-1 px-3.5 py-3">
            <ShieldCheck className="mt-0.5 size-4 shrink-0 text-accent" aria-hidden />
            <div>
              <p className="text-secondary font-medium text-fg">{t("bench.share.privacyTitle")}</p>
              <p className="mt-1 text-secondary text-fg-2">{t("bench.share.privacyBody")}</p>
            </div>
          </div>
          <p className="mt-3 text-caption text-fg-3">
            {signingIn
              ? t("bench.share.waiting")
              : account
                ? t("bench.share.signedInAs", { name: account.nickname })
                : t("bench.share.signedOut")}
          </p>
        </>
      )}

      <h3 className="mt-5 text-secondary font-semibold text-fg">{t("bench.share.contains")}</h3>
      <ul className="mt-2 list-disc space-y-1 ps-5 text-secondary text-fg-2">
        {ITEMS.map((item) => (
          <li key={item}>{t(`bench.share.items.${item}`)}</li>
        ))}
      </ul>
      <p className="mt-2 text-caption text-fg-3">{t("bench.share.notIn")}</p>

      <div className="mt-5 flex items-center justify-between gap-4">
        <h3 className="text-secondary font-semibold text-fg">{t("bench.share.payload")}</h3>
        <Button size="sm" variant="ghost" className="-me-2" disabled={!preview || screenshot} onClick={() => void copy()}>
          {copied ? <Check /> : <Copy />} {copied ? t("bench.share.copied") : t("bench.share.copy")}
        </Button>
      </div>
      <pre
        data-selectable
        aria-busy={!preview}
        className="mt-2 max-h-64 overflow-auto rounded-lg border border-line bg-black/35 p-3 font-mono text-caption leading-5 whitespace-pre text-fg-2"
      >
        {screenshot ? t("bench.share.hidden") : preview?.pretty ?? " "}
      </pre>
    </Dialog>
  )
}
