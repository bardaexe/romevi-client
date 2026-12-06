import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Recursos gráficos",
  "value": {
    "ready": "Prontos",
    "missing": "Faltando",
  },
  "ready": "Tem os recursos gráficos de que esta versão precisa",
  "unknown": "Não lidos neste PC",
  "headline": "Falta a este PC um recurso gráfico de que esta versão precisa",
  "need": {
    "mesh": "Precisa de uma placa de vídeo mais nova: GeForce GTX 16 ou RTX, Radeon RX 6000, Intel Arc ou mais recente",
    "driver": "Precisa de um driver de vídeo mais recente",
    "rebarCard": "Precisa de uma GeForce RTX 30 ou mais nova, por causa do Resizable BAR",
    "windows": "Precisa do Windows 11 24H2 e de Resizable BAR",
    "rebar": "Precisa de Resizable BAR, ativado na BIOS do PC",
  },
} satisfies Translation<typeof en>
