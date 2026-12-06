import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Descargando",
    resolving: "Desempaquetando",
    checking_out: "Escribiendo archivos",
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
  failed: { one: "{count} no se pudo crear", other: "{count} no se pudieron crear" },
} satisfies Translation<typeof en>
