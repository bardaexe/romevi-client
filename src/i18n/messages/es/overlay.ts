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
  quitKey: {
    label: "Atajo para salir",
    hint: "Al pulsarlas en el juego, estas teclas lo cierran como Detener, así se conservan los shaders compilados y el siguiente inicio es más rápido. Haz clic y pulsa las teclas: Esc mantiene las actuales, Retroceso lo desactiva.",
    press: "Pulsa las teclas…",
    addModifier: "Añade Ctrl o Alt…",
    off: "Desactivado",
    reset: "Predeterminado",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Mayús",
  },
} satisfies Translation<typeof en>
