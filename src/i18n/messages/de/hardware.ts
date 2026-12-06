import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Grafikfunktionen",
  "value": {
    "ready": "Vorhanden",
    "missing": "Fehlt",
  },
  "ready": "Hat die Grafikfunktionen, die dieser Build braucht",
  "unknown": "Auf diesem PC nicht ausgelesen",
  "headline": "Diesem PC fehlt eine Grafikfunktion, die dieser Build braucht",
  "need": {
    "mesh": "Braucht eine neuere Grafikkarte: GeForce GTX 16 oder RTX, Radeon RX 6000, Intel Arc oder neuer",
    "driver": "Braucht einen neueren Grafiktreiber",
    "rebarCard": "Braucht eine GeForce RTX 30 oder neuer, für Resizable BAR",
    "windows": "Braucht Windows 11 24H2 und Resizable BAR",
    "rebar": "Braucht Resizable BAR, im BIOS des PCs eingeschaltet",
  },
} satisfies Translation<typeof en>
