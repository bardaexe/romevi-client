import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Herunterladen",
    resolving: "Entpacken",
    checking_out: "Dateien schreiben",
    compiling: "Erstellen",
    translating: "Shader vorbereiten",
    pipelines: "Pipelines vorbereiten",
    storing: "Pipelines speichern",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} von {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} ließ sich nicht erstellen", other: "{count} ließen sich nicht erstellen" },
} satisfies Translation<typeof en>
