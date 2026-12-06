import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Funciones gráficas",
  "value": {
    "ready": "Listas",
    "missing": "Faltan",
  },
  "ready": "Tiene las funciones gráficas que necesita esta versión",
  "unknown": "No se pudo leer en este PC",
  "headline": "A este PC le falta una función gráfica que necesita esta versión",
  "need": {
    "mesh": "Necesita una tarjeta gráfica más nueva: GeForce GTX 16 o RTX, Radeon RX 6000, Intel Arc o posterior",
    "driver": "Necesita un controlador gráfico más reciente",
    "rebarCard": "Necesita una GeForce RTX 30 o más nueva, por Resizable BAR",
    "windows": "Necesita Windows 11 24H2 y Resizable BAR",
    "rebar": "Necesita Resizable BAR, activado en la BIOS del PC",
  },
} satisfies Translation<typeof en>
