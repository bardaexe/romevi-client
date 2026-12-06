import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Letöltés",
    resolving: "Kicsomagolás",
    checking_out: "Fájlok írása",
    compiling: "Fordítás",
    translating: "Árnyalók előkészítése",
    pipelines: "Pipeline-ok előkészítése",
    storing: "Pipeline-ok tárolása",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} / {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} nem készült el", other: "{count} nem készült el" },
} satisfies Translation<typeof en>
