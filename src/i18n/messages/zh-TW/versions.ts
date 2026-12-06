import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "版本",
  intro: "安裝此專案較舊或較新的版本，例如回到一個能正常執行的版本。",
  introRelease: "此專案中有適用於這台電腦下載的發行版本。",
  show: "顯示版本",
  loading: "正在載入版本…",
  empty: "沒有可顯示的版本。",
  installed: "已安裝",
  install: "安裝此版本",
  commit: "提交 {commit}",
  prerelease: "預先發行",
  showAll: "顯示全部 {count} 個",
  retry: "重試",
  error: {
    rateLimit: "GitHub 正在限制來自此網路的要求。請幾分鐘後再試。",
    unavailable: "無法列出此專案的版本。",
    error: "無法載入版本。",
  },
  confirm: {
    title: "安裝 {version}？",
    kept: "目前的組建會保留為上一個組建，你可以在此分頁中還原它。",
    replaced: "這會取代你目前的版本。",
    action: "安裝",
  },
} satisfies Translation<typeof en>
