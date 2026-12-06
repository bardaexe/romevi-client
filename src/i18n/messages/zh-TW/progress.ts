import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "正在下載",
    resolving: "正在解包",
    checking_out: "正在寫入檔案",
    compiling: "正在建置",
    translating: "正在準備著色器",
    pipelines: "正在準備管線",
    storing: "正在儲存管線",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} / {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { other: "{count} 個無法產生" },
} satisfies Translation<typeof en>
