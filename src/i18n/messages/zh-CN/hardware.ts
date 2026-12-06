import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "图形功能",
  "value": {
    "ready": "已具备",
    "missing": "缺少",
  },
  "ready": "具备此版本所需的图形功能",
  "unknown": "未能在此电脑上读取",
  "headline": "此电脑缺少此版本所需的图形功能",
  "need": {
    "mesh": "需要更新的显卡：GeForce GTX 16 或 RTX、Radeon RX 6000、Intel Arc 或更新型号",
    "driver": "需要更新的显卡驱动",
    "rebarCard": "需要 GeForce RTX 30 或更新的显卡，才能使用 Resizable BAR",
    "windows": "需要 Windows 11 24H2 和 Resizable BAR",
    "rebar": "需要在电脑 BIOS 中开启 Resizable BAR",
  },
} satisfies Translation<typeof en>
