import { Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"

/** Settings › Privacy: no question when a session ends. Off by default. */
export function NeverAskShareRow() {
  const t = useT()
  const on = useStore((s) => s.snap?.settings.never_ask_share ?? false)
  return (
    <Row label={t("bench.settings.neverAsk")} hint={t("bench.settings.neverAskHint")}>
      <Switch checked={on} onCheckedChange={(value) => void run({ type: "set_never_ask_share", value })} aria-label={t("bench.settings.neverAsk")} />
    </Row>
  )
}
