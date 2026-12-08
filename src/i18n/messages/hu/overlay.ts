import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Játék közbeni sáv",
    justStarted: "Most indult",
    minutes: "{minutes} perc",
    hours: "{hours} óra {minutes} perc",
    showLauncher: "Indító megjelenítése",
    stop: "Leállítás",
    stopping: "Leállítás…",
    hint: "A Ctrl+Shift+H elrejti vagy megjeleníti ezt a sávot.",
    hintNoKey: "Egy másik program használja a Ctrl+Shift+H billentyűket, ezért most nem lehet vele elrejteni a sávot.",
  },
  settings: {
    label: "Játék közbeni sáv",
    hint: "Vékony sáv a képernyő tetején játék közben: a build, a játékidő, az Indító megjelenítése és a Leállítás. Csak akkor látszik, ha a játék van elöl; a Ctrl+Shift+H elrejti.",
  },
  quitKey: {
    label: "Kilépés gyorsbillentyű",
    hint: "A játékban lenyomva ezek a billentyűk úgy zárják be, mint a Leállítás, így a lefordított shaderek megmaradnak, és a következő indítás gyorsabb. Kattints, majd nyomd le a billentyűket: az Esc megtartja a mostaniakat, a Backspace kikapcsolja.",
    press: "Nyomd le a billentyűket…",
    addModifier: "Adj hozzá Ctrl-t vagy Altot…",
    off: "Ki",
    reset: "Alapértelmezett",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} satisfies Translation<typeof en>
