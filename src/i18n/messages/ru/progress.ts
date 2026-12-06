import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "Загрузка",
    resolving: "Распаковка",
    checking_out: "Запись файлов",
    compiling: "Сборка",
    translating: "Подготовка шейдеров",
    pipelines: "Подготовка конвейеров",
    storing: "Сохранение конвейеров",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} из {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} не удалось создать", few: "{count} не удалось создать", many: "{count} не удалось создать", other: "{count} не удалось создать" },
} satisfies Translation<typeof en>
