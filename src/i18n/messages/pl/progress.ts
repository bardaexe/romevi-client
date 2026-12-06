import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Pobieranie",
    resolving: "Rozpakowywanie",
    checking_out: "Zapisywanie plików",
    compiling: "Budowanie",
    translating: "Przygotowanie shaderów",
    pipelines: "Przygotowanie potoków",
    storing: "Zapisywanie potoków",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} z {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} nie udało się utworzyć", few: "{count} nie udało się utworzyć", many: "{count} nie udało się utworzyć", other: "{count} nie udało się utworzyć" },
} satisfies Translation<typeof en>
