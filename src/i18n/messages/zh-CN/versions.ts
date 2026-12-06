import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "版本",
  intro: "安装此项目的更早或更新版本，例如回到一个能正常运行的版本。",
  introRelease: "此项目中有适用于这台电脑下载的发布版本。",
  show: "显示版本",
  loading: "正在加载版本…",
  empty: "没有可显示的版本。",
  installed: "已安装",
  install: "安装此版本",
  commit: "提交 {commit}",
  prerelease: "预发布",
  showAll: "显示全部 {count} 个",
  retry: "重试",
  error: {
    rateLimit: "GitHub 正在限制来自此网络的请求。请几分钟后再试。",
    unavailable: "无法列出此项目的版本。",
    error: "无法加载版本。",
  },
  confirm: {
    title: "安装 {version}？",
    kept: "当前的构建会保留为上一个构建，你可以在此标签页中恢复它。",
    replaced: "这会替换你当前的版本。",
    action: "安装",
  },
} satisfies Translation<typeof en>
