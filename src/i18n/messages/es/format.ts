import type en from "../en/format"
import type { Translation } from "../../types"

export default {
  stage: {
    update_failed: "Actualización fallida",
    failed: "Error",
    downloading: "Descargando",
    building: "Compilando",
    warming: "Precompilando",
    installing_tools: "Instalando herramientas",
    uninstalling: "Desinstalando",
    moving: "Moviendo",
    importing: "Importando",
    checking: "Comprobando",
    playing: "Jugando",
  },
  mode: {
    fast: { label: "Rápido", detail: "Series S a media escala, ahorro de memoria activado: para tarjetas de 8 GB o 16 GB de RAM" },
    balanced: { label: "Equilibrado", detail: "Series S a tres cuartos, ajustado a tu pantalla" },
    best: { label: "Máxima calidad", detail: "Series X a resolución completa, ajustado a tu pantalla" },
  },
  output: {
    default: "Predeterminada del juego",
    screen: "Ajustar a la pantalla (16:9)",
  },
  /** Memory saver levels (MEMORY_SAVERS in src/lib/format.ts). */
  memory: {
    Normal: "Normal",
    Light: "Ligero (16 GB de RAM)",
    VeryLight: "Muy ligero (texturas más suaves)",
  },
  theme: {
    dark: "Oscuro",
    light: "Claro",
    calm: "Sereno",
    paws: "Patitas",
  },
  sort: {
    personalFps: "FPS personales",
    listing: "Orden de VIPortLive",
    name: "Nombre",
    fps: "Tasa de fotogramas",
    stars: "Estrellas",
    commits: "Commits recientes",
  },
  compat: {
    gpu: "Tarjeta gráfica",
    ram: "Memoria del sistema",
    vram: "Memoria de video",
    commit: "Límite de commit",
    noCommitUsage: "El autor no reportó el pico de commit",
    commitUnknown: "No se leyó el límite de commit en este PC",
    commitAbove: "Por encima del pico de commit de {amount} reportado por el autor, con margen de sobra",
    commitBelow: "Por debajo del pico de commit de {amount} reportado por el autor, más un margen de seguridad",
    madeForYours: "Hecho para tarjetas {vendor}, como la tuya",
    madeFor: "Hecho para tarjetas {cards}",
    noCards: "El autor no ha indicado en qué tarjetas funciona",
    noUsage: "Sin uso reportado",
    reported: "El autor reportó alrededor de {amount}",
    above: "Por encima de los {amount} que reportó el autor",
    close: "Cerca de los {amount} que reportó el autor",
    below: "Por debajo de los {amount} que reportó el autor",
    headline: {
      card: "Hecho para {cards}: podría no iniciar o ir lento en tu tarjeta.",
      memory: "Podría ir lento en tu PC: usó más memoria en el del autor.",
      close: "Cerca de lo que tiene tu PC: podría ir un poco más lento que en el del autor.",
      good: "Buena compatibilidad con tu PC, según lo reportado por su autor.",
      unknown: "Aún no se sabe lo suficiente para compararlo con tu PC.",
    },
    warning: {
      card: "Hecho para tarjetas {cards}, no {vendor}",
      ram: "Usó {used} de memoria en el PC del autor; el tuyo tiene {have}",
      vram: "Usó {used} de memoria de video en el PC del autor; el tuyo tiene {have}",
      commit: "Pico de commit de {used} en el PC del autor; el límite de commit de este PC es {have}",
      close: "Cerca de los límites de tu PC: podría ir un poco más lento",
    },
  },
} satisfies Translation<typeof en>
