import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "圖形功能",
  "value": {
    "ready": "已具備",
    "missing": "缺少",
  },
  "ready": "具備此版本所需的圖形功能",
  "unknown": "無法在這台電腦上讀取",
  "headline": "這台電腦缺少此版本所需的圖形功能",
  "need": {
    "mesh": "需要較新的顯示卡：GeForce GTX 16 或 RTX、Radeon RX 6000、Intel Arc 或更新型號",
    "driver": "需要較新的顯示卡驅動程式",
    "rebarCard": "需要 GeForce RTX 30 或更新的顯示卡，才能使用 Resizable BAR",
    "windows": "需要 Windows 11 24H2 和 Resizable BAR",
    "rebar": "需要在電腦 BIOS 中開啟 Resizable BAR",
  },
} satisfies Translation<typeof en>
