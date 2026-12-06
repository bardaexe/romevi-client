import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Téléchargement",
    resolving: "Décompression",
    checking_out: "Écriture des fichiers",
    compiling: "Compilation",
    translating: "Préparation des shaders",
    pipelines: "Préparation des pipelines",
    storing: "Enregistrement des pipelines",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} sur {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} n’a pas pu être créé", other: "{count} n’ont pas pu être créés" },
} satisfies Translation<typeof en>
