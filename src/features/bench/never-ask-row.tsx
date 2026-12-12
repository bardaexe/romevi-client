import { Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"

/**
 * Settings › Privacy: whether each session of a ROME VI build goes to the portal's benchmark
 * when it ends (src-tauri/src/launcher.rs `keep_and_share`). On by default, unless the player
 * had asked never to be asked about sharing. It took the place of that row, and its name.
 */
export function NeverAskShareRow() {
  const t = useT()
  const on = useStore((s) => s.snap?.settings.share_sessions ?? true)
  return (
    <Row label={t("bench.settings.share")} hint={t("bench.settings.shareHint")}>
      <Switch checked={on} onCheckedChange={(value) => void run({ type: "set_share_sessions", value })} aria-label={t("bench.settings.share")} />
    </Row>
  )
}
