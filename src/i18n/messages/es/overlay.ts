import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Barra en el juego",
    justStarted: "Recién iniciado",
    minutes: "{minutes} min",
    hours: "{hours} h {minutes} min",
    showLauncher: "Mostrar el launcher",
    stop: "Detener",
    stopping: "Deteniendo…",
    hint: "Ctrl+Mayús+H oculta o muestra esta barra.",
    hintNoKey: "Otro programa usa Ctrl+Mayús+H, así que ahora no se puede ocultar la barra con ese atajo.",
  },
  settings: {
    label: "Barra en el juego",
    hint: "Una barra fina en la parte superior de la pantalla mientras juegas: la build, el tiempo de juego, Mostrar el launcher y Detener. Solo aparece cuando el juego está al frente, y Ctrl+Mayús+H la oculta.",
  },
} satisfies Translation<typeof en>
