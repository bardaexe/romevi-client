import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Fonctions graphiques",
  "value": {
    "ready": "Présentes",
    "missing": "Manquantes",
  },
  "ready": "A les fonctions graphiques dont ce build a besoin",
  "unknown": "Non lues sur ce PC",
  "headline": "Il manque à ce PC une fonction graphique dont ce build a besoin",
  "need": {
    "mesh": "Demande une carte graphique plus récente : GeForce GTX 16 ou RTX, Radeon RX 6000, Intel Arc ou plus récente",
    "driver": "Demande un pilote graphique plus récent",
    "rebarCard": "Demande une GeForce RTX 30 ou plus récente, pour le Resizable BAR",
    "windows": "Demande Windows 11 24H2 et le Resizable BAR",
    "rebar": "Demande le Resizable BAR, activé dans le BIOS du PC",
  },
} satisfies Translation<typeof en>
