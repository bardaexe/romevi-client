import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Baixando",
    resolving: "Descompactando",
    checking_out: "Gravando arquivos",
    compiling: "Compilando",
    translating: "Preparando shaders",
    pipelines: "Preparando pipelines",
    storing: "Guardando pipelines",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} de {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} não pôde ser criado", other: "{count} não puderam ser criados" },
} satisfies Translation<typeof en>
