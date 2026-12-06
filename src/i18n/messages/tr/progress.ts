import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "İndiriliyor",
    resolving: "Açılıyor",
    checking_out: "Dosyalar yazılıyor",
    compiling: "Derleniyor",
    translating: "Gölgelendiriciler hazırlanıyor",
    pipelines: "Pipeline'lar hazırlanıyor",
    storing: "Pipeline'lar saklanıyor",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} / {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} tanesi oluşturulamadı", other: "{count} tanesi oluşturulamadı" },
} satisfies Translation<typeof en>
