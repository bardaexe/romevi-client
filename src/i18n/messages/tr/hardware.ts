import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "Grafik özellikleri",
  "value": {
    "ready": "Hazır",
    "missing": "Eksik",
  },
  "ready": "Bu sürümün ihtiyaç duyduğu grafik özelliklerine sahip",
  "unknown": "Bu bilgisayarda okunamadı",
  "headline": "Bu bilgisayarda bu sürümün ihtiyaç duyduğu bir grafik özelliği yok",
  "need": {
    "mesh": "Daha yeni bir ekran kartı gerekiyor: GeForce GTX 16 veya RTX, Radeon RX 6000, Intel Arc ya da daha yenisi",
    "driver": "Daha yeni bir ekran kartı sürücüsü gerekiyor",
    "rebarCard": "Resizable BAR için GeForce RTX 30 veya daha yeni bir kart gerekiyor",
    "windows": "Windows 11 24H2 ve Resizable BAR gerekiyor",
    "rebar": "Bilgisayarın BIOS'unda açılmış Resizable BAR gerekiyor",
  },
} satisfies Translation<typeof en>
