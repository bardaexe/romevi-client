import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Панель в игре",
    justStarted: "Только что запущена",
    minutes: "{minutes} мин",
    hours: "{hours} ч {minutes} мин",
    showLauncher: "Показать лаунчер",
    stop: "Остановить",
    stopping: "Остановка…",
    hint: "Ctrl+Shift+H скрывает или показывает эту панель.",
    hintNoKey: "Сочетание Ctrl+Shift+H занято другой программой, поэтому сейчас им нельзя скрыть панель.",
  },
  settings: {
    label: "Панель в игре",
    hint: "Тонкая панель вверху экрана во время игры: сборка, время игры, «Показать лаунчер» и «Остановить». Видна, только пока игра на переднем плане; Ctrl+Shift+H скрывает её.",
  },
} satisfies Translation<typeof en>
