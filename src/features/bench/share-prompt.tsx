import { useEffect, useRef } from "react"
import { toast } from "sonner"
import { t } from "@/i18n"
import { allProjects, run, useStore } from "@/lib/store"
import { useShare } from "./share-store"

/** Sessions shorter than this are not worth asking about. */
const ASK_AFTER_SECONDS = 120

/**
 * When a session ends while the window is open, asks once whether to share it: a
 * notification with "Share this session" and "Never ask". Nothing is sent from here: the
 * first opens the share dialog. Off with Settings › Never ask.
 */
export function useSharePrompt() {
  const seen = useRef<Set<string> | null>(null)
  const latest = useStore((s) =>
    s.snap
      ? allProjects(s.snap)
          .map((p) => {
            const last = p.sessions.at(-1)
            return last ? `${p.repo}\n${last.at}` : ""
          })
          .filter(Boolean)
          .join("\t")
      : null,
  )
  useEffect(() => {
    if (latest === null) return
    const keys = latest ? latest.split("\t") : []
    if (seen.current === null) {
      // The sessions already there when the window opened were asked about before, or not at all.
      seen.current = new Set(keys)
      return
    }
    const snap = useStore.getState().snap
    for (const key of keys) {
      if (seen.current.has(key)) continue
      seen.current.add(key)
      if (!snap || snap.settings.never_ask_share || useStore.getState().screenshot) continue
      const [repo, started] = key.split("\n")
      const project = allProjects(snap).find((p) => p.repo === repo)
      const session = project?.sessions.at(-1)
      if (!project || !session || !session.b || session.len < ASK_AFTER_SECONDS) continue
      toast(t("bench.prompt.title"), {
        description: t("bench.prompt.body", { name: project.name }),
        duration: 20_000,
        action: {
          label: t("bench.report.share"),
          onClick: () => useShare.getState().open({ repo, at: Number(started) }),
        },
        cancel: {
          label: t("bench.prompt.never"),
          onClick: () => void run({ type: "set_never_ask_share", value: true }, t("bench.prompt.neverDone")),
        },
      })
    }
  }, [latest])
}
