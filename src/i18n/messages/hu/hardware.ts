import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Grafikus funkciók",
  "value": {
    "ready": "Megvannak",
    "missing": "Hiányzik",
  },
  "ready": "Megvannak a build által igényelt grafikus funkciók",
  "unknown": "Ezen a gépen nem sikerült kiolvasni",
  "headline": "Ebből a gépből hiányzik egy grafikus funkció, amely a buildhez kell",
  "need": {
    "mesh": "Újabb videókártya kell: GeForce GTX 16 vagy RTX, Radeon RX 6000, Intel Arc vagy újabb",
    "driver": "Újabb grafikus illesztőprogram kell",
    "rebarCard": "GeForce RTX 30 vagy újabb kártya kell a Resizable BAR miatt",
    "windows": "Windows 11 24H2 és Resizable BAR kell",
    "rebar": "Resizable BAR kell, a gép BIOS-ában bekapcsolva",
  },
} satisfies Translation<typeof en>
