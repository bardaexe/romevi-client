import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Leiste im Spiel",
    justStarted: "Gerade gestartet",
    minutes: "{minutes} Min.",
    hours: "{hours} Std. {minutes} Min.",
    showLauncher: "Launcher zeigen",
    stop: "Beenden",
    stopping: "Wird beendet …",
    hint: "Strg+Umschalt+H blendet diese Leiste aus oder ein.",
    hintNoKey: "Ein anderes Programm nutzt Strg+Umschalt+H, darum lässt sich die Leiste damit gerade nicht ausblenden.",
  },
  settings: {
    label: "Leiste im Spiel",
    hint: "Eine schmale Leiste oben am Bildschirm, während du spielst: der Build, die Spielzeit, Launcher zeigen und Beenden. Sie erscheint nur, solange das Spiel vorne ist; Strg+Umschalt+H blendet sie aus.",
  },
} satisfies Translation<typeof en>
