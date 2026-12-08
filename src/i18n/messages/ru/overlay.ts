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
  quitKey: {
    label: "Клавиши выхода",
    hint: "Нажатые в игре, эти клавиши закрывают её так же, как «Остановить»: скомпилированные шейдеры сохраняются, и следующий запуск быстрее. Нажмите на кнопку, затем на клавиши: Esc оставляет текущие, Backspace отключает.",
    press: "Нажмите клавиши…",
    addModifier: "Добавьте Ctrl или Alt…",
    off: "Выкл.",
    reset: "По умолчанию",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} satisfies Translation<typeof en>
