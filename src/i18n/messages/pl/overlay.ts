import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Pasek w grze",
    justStarted: "Właśnie uruchomiono",
    minutes: "{minutes} min",
    hours: "{hours} godz. {minutes} min",
    showLauncher: "Pokaż launcher",
    stop: "Zatrzymaj",
    stopping: "Zatrzymywanie…",
    hint: "Ctrl+Shift+H ukrywa lub pokazuje ten pasek.",
    hintNoKey: "Inny program używa Ctrl+Shift+H, więc teraz nie można nim ukryć paska.",
  },
  settings: {
    label: "Pasek w grze",
    hint: "Cienki pasek u góry ekranu podczas gry: build, czas gry, Pokaż launcher i Zatrzymaj. Widać go tylko, gdy gra jest na pierwszym planie; Ctrl+Shift+H go ukrywa.",
  },
  quitKey: {
    label: "Skrót wyjścia",
    hint: "Naciśnięte w grze, te klawisze zamykają ją tak jak Zatrzymaj, więc skompilowane shadery zostają, a następne uruchomienie jest szybsze. Kliknij, potem naciśnij klawisze: Esc zostawia obecne, Backspace wyłącza skrót.",
    press: "Naciśnij klawisze…",
    addModifier: "Dodaj Ctrl lub Alt…",
    off: "Wyłączony",
    reset: "Domyślny",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} satisfies Translation<typeof en>
