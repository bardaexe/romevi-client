import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Barre en jeu",
    justStarted: "Vient de démarrer",
    minutes: "{minutes} min",
    hours: "{hours} h {minutes} min",
    showLauncher: "Afficher le launcher",
    stop: "Arrêter",
    stopping: "Arrêt…",
    hint: "Ctrl+Maj+H masque ou affiche cette barre.",
    hintNoKey: "Un autre programme utilise Ctrl+Maj+H : cette barre ne peut pas être masquée avec ce raccourci pour le moment.",
  },
  settings: {
    label: "Barre en jeu",
    hint: "Une fine barre en haut de l'écran pendant que vous jouez : le build, le temps de jeu, Afficher le launcher et Arrêter. Elle n'apparaît que lorsque le jeu est au premier plan, et Ctrl+Maj+H la masque.",
  },
} satisfies Translation<typeof en>
