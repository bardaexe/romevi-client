import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "正在下载",
    resolving: "正在解包",
    checking_out: "正在写入文件",
    compiling: "正在构建",
    translating: "正在准备着色器",
    pipelines: "正在准备管线",
    storing: "正在存储管线",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} / {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { other: "{count} 个无法生成" },
} satisfies Translation<typeof en>
